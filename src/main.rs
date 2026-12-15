use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{env, sync::Arc, time::Duration};
use tokio::sync::Mutex;
use tokio_tungstenite::{connect_async, tungstenite::Message};

#[derive(Clone)]
struct AccountConfig {
    index: usize,
    token: String,
    guild_id: String,
    channel_id: String,
    self_mute: bool,
    self_deaf: bool,
    self_video: bool,
}

fn parse_bool_env(key: &str, default: bool) -> bool {
    match env::var(key) {
        Ok(val) => matches!(val.trim().to_lowercase().as_str(), "1" | "true" | "yes" | "on"),
        Err(_) => default,
    }
}

fn load_configs() -> Vec<AccountConfig> {
    let self_mute = parse_bool_env("SELF_MUTE", true);
    let self_deaf = parse_bool_env("SELF_DEAF", true);
    let self_video = parse_bool_env("SELF_VIDEO", false);

    // Hỗ trợ cấu hình nhiều tài khoản phân tách bằng dấu phẩy (DISCORD_TOKENS, GUILD_IDS, VOICE_CHANNEL_IDS)
    if let (Ok(tokens), Ok(guilds), Ok(channels)) = (
        env::var("DISCORD_TOKENS"),
        env::var("GUILD_IDS"),
        env::var("VOICE_CHANNEL_IDS"),
    ) {
        let t_list: Vec<&str> = tokens.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        let g_list: Vec<&str> = guilds.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
        let c_list: Vec<&str> = channels.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();

        if !t_list.is_empty() && t_list.len() == g_list.len() && g_list.len() == c_list.len() {
            return t_list
                .into_iter()
                .zip(g_list)
                .zip(c_list)
                .enumerate()
                .map(|(i, ((token, guild_id), channel_id))| AccountConfig {
                    index: i + 1,
                    token: token.to_string(),
                    guild_id: guild_id.to_string(),
                    channel_id: channel_id.to_string(),
                    self_mute,
                    self_deaf,
                    self_video,
                })
                .collect();
        }
    }

    // Mặc định: cấu hình 1 tài khoản (DISCORD_TOKEN, GUILD_ID, VOICE_CHANNEL_ID)
    let token = env::var("DISCORD_TOKEN").expect("Thiếu biến môi trường DISCORD_TOKEN");
    let guild_id = env::var("GUILD_ID").expect("Thiếu biến môi trường GUILD_ID");
    let channel_id = env::var("VOICE_CHANNEL_ID").expect("Thiếu biến môi trường VOICE_CHANNEL_ID");

    vec![AccountConfig {
        index: 1,
        token: token.trim().to_string(),
        guild_id: guild_id.trim().to_string(),
        channel_id: channel_id.trim().to_string(),
        self_mute,
        self_deaf,
        self_video,
    }]
}

#[tokio::main]
async fn main() {
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Không thể khởi tạo rustls CryptoProvider");

    let configs = load_configs();
    println!("Khởi động Discord AutoVoice (Rust) cho {} tài khoản...", configs.len());

    let mut handles = Vec::new();
    for cfg in configs {
        handles.push(tokio::spawn(async move {
            let mut backoff_secs = 5u64;
            loop {
                println!("[Acc #{}] Đang kết nối tới Discord Gateway...", cfg.index);
                match run_gateway(&cfg, &mut backoff_secs).await {
                    Ok(()) => println!("[Acc #{}] Phiên kết nối đã đóng.", cfg.index),
                    Err(e) => eprintln!("[Acc #{}] Lỗi kết nối: {e}", cfg.index),
                }
                println!("[Acc #{}] Thử kết nối lại sau {} giây...", cfg.index, backoff_secs);
                tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
                backoff_secs = (backoff_secs * 2).min(60);
            }
        }));
    }

    for h in handles {
        let _ = h.await;
    }
}

async fn run_gateway(
    cfg: &AccountConfig,
    backoff_secs: &mut u64,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let url = "wss://gateway.discord.gg/?v=10&encoding=json";
    let (ws_stream, _) = connect_async(url).await?;
    let (write, mut read) = ws_stream.split();
    let write = Arc::new(Mutex::new(write));
    let seq = Arc::new(Mutex::new(None::<u64>));
    let mut hb_task: Option<tokio::task::JoinHandle<()>> = None;
    let mut my_user_id: Option<String> = None;

    while let Some(msg) = read.next().await {
        let msg = msg?;
        let text = match msg {
            Message::Text(t) => t,
            Message::Close(frame) => {
                println!("[Acc #{}] Gateway đóng kết nối: {:?}", cfg.index, frame);
                break;
            }
            _ => continue,
        };

        let payload: Value = serde_json::from_str(&text)?;
        if let Some(s) = payload["s"].as_u64() {
            *seq.lock().await = Some(s);
        }

        match payload["op"].as_u64() {
            // Opcode 10: Hello -> Bắt đầu Heartbeat và gửi Identify
            Some(10) => {
                if let Some(handle) = hb_task.take() {
                    handle.abort();
                }

                let interval_ms = payload["d"]["heartbeat_interval"].as_u64().unwrap_or(41250);
                let write_hb = Arc::clone(&write);
                let seq_hb = Arc::clone(&seq);

                hb_task = Some(tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let mut ticker = tokio::time::interval(Duration::from_millis(interval_ms));
                    loop {
                        ticker.tick().await;
                        let current_seq = *seq_hb.lock().await;
                        let hb = json!({ "op": 1, "d": current_seq }).to_string();
                        if write_hb.lock().await.send(Message::Text(hb)).await.is_err() {
                            break;
                        }
                    }
                }));

let identify = json!({
                    "op": 2,
                    "d": {
                        "token": cfg.token,
                        "capabilities": 16381,
                        "properties": {
                            "os": "Windows",
                            "browser": "Chrome",
                            "device": ""
                        },
                        "presence": {
                            "status": "online",
                            "since": 0,
                            "activities": [],
                            "afk": false
                        },
                        "compress": false
                    }
                })
                .to_string();

                write.lock().await.send(Message::Text(identify)).await?;
            }

            // Opcode 1: Server yêu cầu gửi Heartbeat ngay lập tức
            Some(1) => {
                let current_seq = *seq.lock().await;
                let hb = json!({ "op": 1, "d": current_seq }).to_string();
                write.lock().await.send(Message::Text(hb)).await?;
            }

            // Opcode 0: Dispatch Event
            Some(0) => {
                let event = payload["t"].as_str().unwrap_or("");
                if event == "READY" {
                    *backoff_secs = 5;
                    let tag = payload["d"]["user"]["username"].as_str().unwrap_or("Unknown");
                    let uid = payload["d"]["user"]["id"].as_str().unwrap_or("");
                    if !uid.is_empty() {
                        my_user_id = Some(uid.to_string());
                    }
                    println!("[Acc #{}] Đã đăng nhập: {} (ID: {})", cfg.index, tag, uid);

                    send_voice_state(&write, cfg).await?;
                    println!(
                        "[Acc #{}] Đã gửi yêu cầu vào kênh voice {} (Server: {})",
                        cfg.index, cfg.channel_id, cfg.guild_id
                    );
                } else if event == "VOICE_STATE_UPDATE" {
                    let event_uid = payload["d"]["user_id"].as_str().unwrap_or("");
                    let ch = &payload["d"]["channel_id"];
                    if let Some(ref self_id) = my_user_id {
                        if event_uid == self_id && ch.is_null() {
                            println!("[Acc #{}] Bị rời khỏi kênh voice, tự động vào lại sau 3s...", cfg.index);
                            tokio::time::sleep(Duration::from_secs(3)).await;
                            send_voice_state(&write, cfg).await?;
                        }
                    }
                }
            }

            // Opcode 7 (Reconnect) hoặc Opcode 9 (Invalid Session)
            Some(7) | Some(9) => {
                println!("[Acc #{}] Nhận tín hiệu yêu cầu kết nối lại từ Discord.", cfg.index);
                break;
            }
            _ => {}
        }
    }

    if let Some(handle) = hb_task.take() {
        handle.abort();
    }

    Ok(())
}

async fn send_voice_state<S>(
    write: &Arc<Mutex<S>>,
    cfg: &AccountConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    S: SinkExt<Message> + Unpin,
    S::Error: std::error::Error + Send + Sync + 'static,
{
    let voice_payload = json!({
        "op": 4,
        "d": {
            "guild_id": cfg.guild_id,
            "channel_id": cfg.channel_id,
            "self_mute": cfg.self_mute,
            "self_deaf": cfg.self_deaf,
            "self_video": cfg.self_video
        }
    })
    .to_string();

    write.lock().await.send(Message::Text(voice_payload)).await?;
    Ok(())
}

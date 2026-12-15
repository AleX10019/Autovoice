const { Client } = require('discord.js-selfbot-v13');
const client = new Client({ checkUpdate: false });

const TOKEN = process.env.DISCORD_TOKEN;
const GUILD_ID = process.env.GUILD_ID;
const VOICE_CHANNEL_ID = process.env.VOICE_CHANNEL_ID;

async function joinVoice() {
  try {
    const guild = client.guilds.cache.get(GUILD_ID);
    if (!guild) return console.error('Không tìm thấy Server. Kiểm tra lại GUILD_ID.');

    const channel = guild.channels.cache.get(VOICE_CHANNEL_ID);
    if (!channel) return console.error('Không tìm thấy kênh voice. Kiểm tra lại VOICE_CHANNEL_ID.');

    await client.voice.joinChannel(channel, {
      selfMute: true,
      selfDeaf: true,
      selfVideo: false,
    });
    console.log(`Đã vào kênh voice: ${channel.name}`);
  } catch (err) {
    console.error('Lỗi kết nối voice, thử lại sau 10s:', err);
    setTimeout(joinVoice, 10000);
  }
}

client.on('ready', () => {
  console.log(`Đã đăng nhập: ${client.user.tag}`);
  joinVoice();
});

// Tự động vào lại nếu bị mất kết nối voice
client.on('voiceStateUpdate', (oldState, newState) => {
  if (oldState.id === client.user.id && oldState.channelId && !newState.channelId) {
    console.log('Bị ngắt kết nối voice, đang vào lại...');
    setTimeout(joinVoice, 5000);
  }
});

client.login(TOKEN);

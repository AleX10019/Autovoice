# Discord AutoVoice (Rust Edition)

Phiên bản viết lại bằng **Rust** siêu nhẹ (tiêu thụ ~5–12 MB RAM, không có Garbage Collector) để treo kênh voice Discord 24/7 trên Railway.

## Biến môi trường (Railway Variables)

### Chạy 1 tài khoản (mặc định)
- `DISCORD_TOKEN`: Token tài khoản Discord
- `GUILD_ID`: ID máy chủ (Server ID)
- `VOICE_CHANNEL_ID`: ID kênh voice muốn treo

### Chạy nhiều tài khoản cùng lúc (tùy chọn)
- `DISCORD_TOKENS`: Danh sách token phân tách bằng dấu phẩy (`token1,token2`)
- `GUILD_IDS`: Danh sách ID máy chủ tương ứng (`guild1,guild2`)
- `VOICE_CHANNEL_IDS`: Danh sách ID kênh voice tương ứng (`channel1,channel2`)

### Tùy chọn trạng thái voice (không bắt buộc)
- `SELF_MUTE`: `true` (mặc định) hoặc `false`
- `SELF_DEAF`: `true` (mặc định) hoặc `false`
- `SELF_VIDEO`: `false` (mặc định) hoặc `true`

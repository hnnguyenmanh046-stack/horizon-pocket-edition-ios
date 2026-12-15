# Meteor Lite 0.7.0 • Horizon PE

Mở trong thế giới bằng `/meteor`, `/mt`, `/meteor menu`, `/meteor gui` hoặc **Shift phải**. Trên iPhone chọn **+ Add Button → Keyboard Key → RSHIFT** trong trình sửa điều khiển. Không cần bàn phím vật lý. Cũng có thể vào Options → Mods → Meteor Lite → Settings.

Đây là trang cài đặt gốc của Horizon, không phải ClickGUI Java. Bấm **Category** để chuyển All → Movement → ESP → HUD → Player → Enabled. Ba nút số xoay vòng giá trị. Fullbright điều khiển tùy chọn game; giữ nguyên giới hạn của Horizon khi vào server khác. Save/Load switches giữ một bộ công tắc, không gồm giá trị số hay Fullbright. All off tắt cả HUD của mod, không thay đổi Fullbright.

- `/meteor list` liệt kê; `/mt toggle coords`, `/mt on auto-tool`, `/mt disable fly`. Dùng `toggle` khi tên trùng lệnh như `coords` hoặc `waypoint`.
- `/mt speed` bật/tắt Speed; `/mt speed 1.6`, `/mt fly-speed 3` (1–20), `/mt esp-radius 16` (4–40). Bán kính lớn có thể giảm FPS.
- `/mt search glass`, `/mt waypoint set`, `/mt waypoint clear`. Điểm chết chỉ ghi khi bật Death point. Mốc mới tách theo thế giới và chiều không gian. Mốc cũ không có thông tin thế giới nên cần đặt lại.
- `/mt preset cave`, `explore`, `travel`, `loot` bật thêm một nhóm; `/mt reset` tắt mọi công tắc. `/mt coords`, `/mt nether`, `/mt face north`, `/mt look level`.
- 5 công tắc mới: **Auto tool** chọn trong 9 ô hotbar khi đang đào, **Health and food**, **FPS lows**, **Held item**, **Player tracers** (tối đa 32 người chơi đang được client tải). Khoảng trễ cập nhật hiển thị cài đặt tối đa khoảng 200 ms.
- 7 công tắc mới (0.7.0): **KillAura** tự ngắm và đánh người chơi trong 3,5 khối, **Flying boat** giữ nhảy để thuyền bay lên / Shift để xuống, **Jesus** đi trên mặt nước (Shift để lặn), **High jump** nhảy cao, **Air jump** nhảy trên không, **Fast climb** leo thang nhanh, **Anti void** đưa về chỗ đứng cuối nếu rơi khỏi thế giới. Lệnh: `/mt kill-aura`, `/mt flying-boat`, `/mt jesus`, `/mt high-jump`, `/mt air-jump`, `/mt fast-climb`, `/mt anti-void`.

Ưu tiên thế giới riêng/LAN được phép. Fly, Speed, Noclip có thể bị server chỉnh lại. Tránh bật Auto walk, Auto jump, Auto mine, Auto attack và Fly khi Baritone điều khiển. Xem `LITE-IOS.md` ở gốc repo để build và kiểm thử.

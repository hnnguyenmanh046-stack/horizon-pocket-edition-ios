Litematica Lite: đọc schematic `.litematic` (đặt vào thư mục `schematics/` trong thư mục game)
và hiện khung khối trong thế giới: xanh dương = còn thiếu, đỏ = sai khối. Có Easy Place tự đặt
khối đúng cho bạn, Layer mode xem từng tầng Y, và Material List đếm vật liệu trên màn hình.
Commands: `/schem`.

## Menu (0.2.0)

Options > Mods > Litematica Lite có các nút:

- Boxes on/off — hiện/ẩn khung khối
- Radius — bán kính vẽ khung
- Schematic (tap = next file) — nạp file schematic kế tiếp
- Move schematic to my feet — dời schematic đến chân bạn
- Check materials — đếm nhanh vật liệu còn thiếu
- Unload schematic — gỡ schematic đang nạp
- **Easy place** — bật/tắt tự đặt khối: mỗi tick mod tìm vị trí còn thiếu trong tầm tay
  (4.5 block), chọn slot trong hotbar có đúng khối đó (máy chủ nhận việc đổi slot như bạn
  đổi tay thường), rồi đặt block vào vị trí (nhấp vào mặt khối bên cạnh như đặt tay).
  Khối cần mà không có trong hotbar sẽ được nhắc trong chat (mỗi loại 10 giây một lần).
- **Layer: y <n>** — Layer mode: chỉ hiện và đặt đúng tầng Y đó; nút = lên một tầng
- **Layer down** — xuống một tầng
- **Layer: all** — xem toàn bộ
- **Material list** — hộp nhỏ bên phải màn hình: tổng số còn thiếu + tối đa 8 loại khối
  dạng `tên còn-thiếu/tổng`

Lệnh `/schem` vẫn hoạt động, thêm mới: `/schem layer all|next|prev|<y>`, `/schem place on|off`,
`/schem hud on|off`.

## Dịch từ Litematica (Java)

Đây là bản viết lại nhỏ phía client của phần xem và đặt của
[Litematica](https://github.com/sakura-ryoko/litematica) (LGPL-3.0) cho Horizon: đọc định dạng
`.litematic` (NBT nén gzip, palette + bit-packed BlockStates, nhiều Regions), vẽ khung thiếu/sai,
layer mode, material list và Easy Place. Không có phần paste cả schematic vào thế giới, không
sửa block entity — mod chỉ bao giờ đặt block bằng lệnh đặt bình thường của người chơi.

Nguồn gốc của bản xem đầu tiên (0.1.1) là của repo này; các tính năng 0.2.0 lấy hình thức hoạt
động từ Litematica của sakura-ryoko.

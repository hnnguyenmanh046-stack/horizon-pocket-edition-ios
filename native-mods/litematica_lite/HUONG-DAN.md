# Litematica Lite 0.2.0 — bản native mod cho Horizon PE

Port lại (viết mới hoàn toàn bằng Rust, không sao chép code Java) các tính năng chính của
[Litematica](https://github.com/sakura-ryoko/litematica) cho Horizon Pocket Edition, dựa trên
khung `litematica_lite` có sẵn trong repo và nâng cấp lên 0.2.0.

## Có gì trong bản 0.2.0

| Tính năng | Mô tả |
| --- | --- |
| Xem schematic | Đọc file `.litematic` (NBT gzip, nhiều Regions, palette bit-packed) từ thư mục `schematics/` của game, vẽ khung xanh dương = thiếu, đỏ = sai khối, xuyên tường |
| **Easy Place (mới)** | Mỗi tick tự tìm vị trí thiếu trong tầm tay 4.5 block, tự chọn slot hotbar có đúng khối đó (máy chủ nhận việc đổi slot như đổi tay thường), đặt block bằng cú click chuẩn vào mặt khối bên cạnh. Tối đa 2 block/tick. Thiếu khối trong hotbar thì nhắc chat (10 giây/lần/loại) |
| **Layer mode (mới)** | Chỉ xem (và Easy Place chỉ đặt) đúng 1 tầng Y: `/schem layer <y>` hay nút Layer; next/prev/all |
| **Material List HUD (mới)** | Hộp nhỏ bên phải màn hình: tổng thiếu + 8 loại nhiều nhất dạng `tên còn/tổng`, cập nhật mỗi giây |
| Cài đặt trong game | Options > Mods > Litematica Lite: 11 nút bấm, không cần gõ lệnh |

Lệnh: `/schem list | load <name> | here | pos x y z | move x y z | radius <4-48> | materials |
on | off | clear | layer all|next|prev|<y> | place on|off | hud on|off`

## Cài vào repo

Copy đè thư mục `native-mods/litematica_lite/` (trong ZIP) lên thư mục cùng tên trong repo
`horizon-pocket-edition-ios` (nhánh `bikini`). Nếu chưa có: tạo thư mục `native-mods/litematica_lite/`
và chép nguyên cây trong ZIP vào.

Cấu trúc bên trong ZIP giữ nguyên chuẩn mod của repo:

```
native-mods/litematica_lite/
├── README.md
├── horizon-native.json          (version 0.2.0)
└── mixins/litematica_lite/
    ├── horizon-mixin.toml       (thêm 2 injections: tick + hud)
    ├── runtime.rs               (logic thuần + NBT + .litematic, 8 test pass)
    ├── render.rs                (thêm lọc Layer mode)
    ├── command.rs               (thêm lệnh layer/place/hud)
    ├── click.rs                 (thêm 5 nút cài đặt mới)
    ├── list.rs / settings.rs    (giữ nguyên)
    ├── tick.rs                  (MỚI — Easy Place + refresh material list)
    └── hud.rs                   (MỚI — hộp Material List)
```

## Build với workflow của bạn

Trong tab Actions → workflow **ios** → Run workflow, thêm `litematica_lite` vào ô
**mods** (cách nhau bởi dấu cách với các mod bạn vẫn build):

```
accurate_placement appleskin armor_status coords_hud ... litematica_lite
```

Job `stage` (Linux) sẽ áp mixins — nếu mọi thứ đúng, không có gì đổi; bản IPA ra là có mod.

## Chơi thử

1. Vào world, đặt file `.litematic` vào thư mục game (Files > On My iPhone > Horizon PE > `schematics` — tạo nếu chưa có).
2. Chat: `/schem load <tên-file>` (không cần đuôi .litematic). Schematic đặt tại chân bạn.
3. Options > Mods > Litematica Lite: bật **Easy place**, cầm đủ block trong hotbar (mod tự chọn slot đúng), đứng gần — block tự dựng theo schematic.
4. Dùng **Layer** để dựng từng tầng, **Material list** để biết còn thiếu gì.

## Ghi chú

- Easy Place chỉ đặt block bằng quyền người chơi bình thường (như bạn tự bấm), không nhồi
  packet — nhưng server với anticheat gắt vẫn có thể cản; tắt bằng `/schem place off`.
- Không bao giờ phá block; chỗ có sẵn khối khác được bỏ qua (chỉ đặt vào chỗ air/replaceable).
- Túi đồ sinh tồn vanilla vốn không cuộn lưới đồ bằng wheel — wheel dùng được ở creative,
  sách công thức, cài đặt và mọi list có cuộn.

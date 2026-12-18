# Meteor Lite + Baritone Lite + Litematica Lite cho Horizon iOS

Bản vá cho nhánh `bikini`, commit `f0f0eb4e8da4230e5b7ff428a8805c2298859f07`: Meteor Lite 0.8.0, Baritone Lite 0.4.1, Litematica Lite 0.4.0. Đây là mã Rust native, **chưa phải IPA**. Không cài các file JAR Java vào iOS.

## Cài mã nguồn và build

1. Tạo nhánh thử từ `bikini`. Giải nén **Horizon-Lite-0.8.0.zip** đè vào thư mục gốc repo (cùng cấp `Cargo.toml`), **hoặc** dùng bản patch dưới đây. Không áp dụng cả hai. Có hai bản sao cho mỗi mod vì workflow lấy mã ở `native-mods/`.
2. Commit và push vào repo của bạn. Trong **Actions → ios → Run workflow** chọn nhánh vừa cập nhật. Điền **mods**: `meteor_lite baritone_lite litematica_lite`. Để trống `catalog_mods`; có thể điền cùng ba ID ở `older_mods` để liệt kê riêng. Chọn `deliver` để giữ IPA, `simulator` nếu muốn kiểm tra khởi động trên máy mô phỏng. Không chỉ push rồi chờ: workflow push tự động chỉ chạy trên `main` và không tự nhúng các mod.
3. Chờ **stage** và **ipa** thành công, lấy artifact IPA chưa ký. Ký và cài theo quy trình iOS của dự án. Vào Options → Mods kiểm tra cả ba công tắc trước khi vào thế giới riêng.

```sh
# Nếu dùng file patch, chạy từ repo sạch, đặt file ở thư mục cha:
git switch -c test/lite-ios f0f0eb4e8da4230e5b7ff428a8805c2298859f07
git apply --check ../Horizon-Lite-0.8.0.patch
git apply --index ../Horizon-Lite-0.8.0.patch
git commit -m 'Meteor Lite 0.8.0 (ClickGUI, KillAura, flying boat) and Litematica Lite 0.4.0 (menu, easy place, pick block, saving)'
git push -u origin test/lite-ios
```

## Mở nhanh trên iPhone

| Mod | Chat trong thế giới | Phím mặc định |
|---|---|---|
| Meteor Lite 0.8.0 | `/meteor` hoặc `/mt` | `RSHIFT` (Shift phải): mở/đóng ClickGUI |
| Baritone Lite 0.4.1 | `/bt` hoặc `/baritone` | `]` (ngoặc vuông phải) |
| Litematica Lite 0.4.0 | `/schem` hoặc `/litematica` | `M`: mở/đóng menu chính; `P`: chọn block dưới tâm ngắm |

Trong trình sửa bố cục cảm ứng MCPE/GoyControl, tạo các nút **+ Add Button → Keyboard Key** và gán các phím trên. Lưu bố cục. Đây là nút tùy chỉnh, không tự xuất hiện trên HUD. Meteor và Litematica mở menu riêng đè lên thế giới (kiểu ClickGUI, không kéo thả được cửa sổ); Baritone dùng trang cài đặt có sẵn.

**Thử nhanh:** vào thế giới phẳng riêng, bấm Shift phải → chọn danh mục Movement → bật Fly hoặc Spider; bấm `...` của KillAura để chỉnh Range, Rotate, Through walls. Cưỡi thuyền, bật Flying boat, giữ nhảy để bay. Bấm `M` → tab Area → đặt Corner 1 và Corner 2 → đặt tên → Save; tab Schematics → Load; bật Easy place ở tab Easy place rồi giữ nút dùng khi nhìn vào block ma. Gõ `/mt waypoint set`, đi ra xa vài block rồi `/bt waypoint`. Thử `/bt thisway 32`, `/bt pause`, `/bt resume`, `/bt stop`. Tránh bật tự di chuyển/đào của cả hai cùng lúc. Chỉ dùng trong thế giới cho phép mod.

## Đối chiếu với bản Java

- [Meteor Client tại 746758c](https://github.com/MeteorDevelopment/meteor-client/blob/746758c/src/main/java/meteordevelopment/meteorclient/systems/modules/Modules.java): 169 dòng `add(new …)` trong sáu nhóm. Bản Horizon có 70 công tắc, chia vào bảy danh mục của ClickGUI. Không lấy 169 trừ 70 để tính số thiếu: Horizon tách nhiều loại ESP và từng dòng HUD thành công tắc riêng. **Chưa có** kéo thả HUD/cửa sổ, hệ addon Java, quản lý kho đầy đủ, Auto Armor, Xray thay bộ dựng hình, Nuker, Scaffold và nhiều module khác. KillAura và Flying boat là bản viết lại, không phải bản chép từ Java.
- [Baritone tại 1cdb177](https://github.com/MeteorDevelopment/baritone/blob/1cdb177/src/main/java/baritone/command/defaults/DefaultCommands.java): bản Rust dùng A* riêng, không dùng bộ xử lý Java. Đã thêm điều khiển, mục tiêu lưu, theo người, tìm block, công cụ, đường dẫn và tích hợp mốc. **Chưa có** Builder/schematic, đào hầm tự động, Farm, Elytra, khám phá dài hạn, cache chunk trên đĩa hay tự đặt block. `/bt` không thay thế mọi lệnh `#` của bản gốc.
- [Litematica (sakura-ryoko)](https://github.com/sakura-ryoko/litematica): bản Rust có xem trước schematic (block thật của pack, lớp, độ mờ, xuyên địa hình), menu chính năm tab, đặt block tự động (easy place), chọn block (pick block) và lưu vùng chọn thành `.litematic` phiên bản 6. **Chưa có** block entity và entity trong file lưu, bảng chọn nâng cao, trợ đặt block (piston, tường lửa…), kiểm tra schematic, các lệnh sửa thế giới của `/litematica`, cấu hình HUD, dựng hình theo ánh sáng thật và chuyển đổi định dạng khác. Đây là bản gần đúng, không phải bản chép 1:1.
- Xem `meteor_lite/README.md`, `baritone_lite/README.md`, `native-mods/litematica_lite/README.md` để tra lệnh và `LITE-COVERAGE.csv` để xem đối chiếu từng tên đăng ký. Các liên hệ tính năng chỉ là gần đúng, không phải tương đương 1:1.

## Kiểm tra

```sh
rustc --edition=2021 --test tests/lite/smoke.rs -o /tmp/lite-smoke
/tmp/lite-smoke --test-threads=1
rustc --edition=2021 --test tests/lite/litematica.rs -o /tmp/litematica-smoke
/tmp/litematica-smoke --test-threads=1
diff -qr meteor_lite native-mods/meteor_lite
diff -qr baritone_lite native-mods/baritone_lite
```

48 bài kiểm thử logic cho Meteor và Baritone, 20 cho Litematica (một bài cần thư mục fixture nên bỏ qua), chạy với Game mô phỏng. Đã chạy `horizon-mixins apply` cho cả ba mod trên bản nguồn của commit nói trên (45 injection, 6 module) và `cargo check -p horizon-client` trên bản stage đó. Máy kiểm thử là Linux, không có Xcode, nên chưa build cho iOS và chưa kiểm tra thao tác thực trên iPhone. Nếu build lỗi, cần log bước stage hoặc lỗi Rust đầu tiên của job ipa để xác định chính xác.

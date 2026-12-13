# Meteor Lite + Baritone Lite cho Horizon iOS

Bản vá cho nhánh `bikini`, commit `246e71a7c78c23ac2d0bc115f0a3db4e25cebf8f`. Đây là mã Rust native, **chưa phải IPA**. Không cài hai file JAR Java vào iOS.

## Cài mã nguồn và build

1. Tạo nhánh thử từ `bikini`. Giải nén **Horizon-Lite-iOS.zip** đè vào thư mục gốc repo (cùng cấp `Cargo.toml`), **hoặc** dùng bản patch dưới đây. Không áp dụng cả hai. Có hai bản sao cho mỗi mod vì workflow lấy mã ở `native-mods/`.
2. Commit và push vào repo của bạn. Trong **Actions → ios → Run workflow** chọn nhánh vừa cập nhật. Điền **mods**: `meteor_lite baritone_lite`. Để trống `catalog_mods`; có thể điền cùng hai ID ở `older_mods` để liệt kê riêng. Chọn `deliver` để giữ IPA, `simulator` nếu muốn kiểm tra khởi động trên máy mô phỏng. Không chỉ push rồi chờ: workflow push tự động chỉ chạy trên `main` và không tự nhúng hai mod.
3. Chờ **stage** và **ipa** thành công, lấy artifact IPA chưa ký. Ký và cài theo quy trình iOS của dự án. Vào Options → Mods kiểm tra cả hai công tắc trước khi vào thế giới riêng.

```sh
# Nếu dùng file patch, chạy từ repo sạch, đặt file ở thư mục cha:
git switch -c test/lite-ios 246e71a7c78c23ac2d0bc115f0a3db4e25cebf8f
git apply --check ../Horizon-Lite.patch
git apply --index ../Horizon-Lite.patch
git commit -m 'Add native Meteor and Baritone menus and navigation tools'
git push -u origin test/lite-ios
```

## Mở nhanh trên iPhone

| Mod | Chat trong thế giới | Phím mặc định |
|---|---|---|
| Meteor Lite 0.5.0 | `/meteor` hoặc `/mt` | `RSHIFT` (Shift phải) |
| Baritone Lite 0.2.0 | `/bt` hoặc `/baritone` | `]` (ngoặc vuông phải) |

Trong trình sửa bố cục cảm ứng MCPE/GoyControl, tạo hai nút **+ Add Button → Keyboard Key** và gán các phím trên. Lưu bố cục. Đây là nút tùy chỉnh, không tự xuất hiện trên HUD. Menu dùng trang cài đặt có sẵn, không phải bản sao ClickGUI của Meteor.

**Thử nhanh:** vào thế giới phẳng riêng, mở `/mt` → Category → chọn HUD → bật Health and food. Gõ `/mt waypoint set`, đi ra xa vài block rồi `/bt waypoint`. Thử `/bt thisway 32`, `/bt pause`, `/bt resume`, `/bt stop`. Tránh bật tự di chuyển/đào của cả hai cùng lúc. Chỉ dùng trong thế giới cho phép mod.

## Đối chiếu với bản Java

- [Meteor Client tại 746758c](https://github.com/MeteorDevelopment/meteor-client/blob/746758c/src/main/java/meteordevelopment/meteorclient/systems/modules/Modules.java): 169 dòng `add(new …)` trong sáu nhóm. Bản Horizon có 51 công tắc cũ + 5 công tắc mới. Không lấy 169 trừ 56 để tính số thiếu: Horizon tách nhiều loại ESP và từng dòng HUD thành công tắc riêng. **Chưa có** trình kéo thả HUD/ClickGUI, hệ addon Java, quản lý kho đầy đủ, Auto Eat, Auto Armor, Xray thay bộ dựng hình, Nuker, Scaffold và nhiều module khác.
- [Baritone tại 1cdb177](https://github.com/MeteorDevelopment/baritone/blob/1cdb177/src/main/java/baritone/command/defaults/DefaultCommands.java): bản Rust dùng A* riêng, không dùng bộ xử lý Java. Đã thêm điều khiển, mục tiêu lưu, theo người, tìm block, công cụ, đường dẫn và tích hợp mốc. **Chưa có** Builder/schematic, đào hầm tự động, Farm, Elytra, khám phá dài hạn, cache chunk trên đĩa hay tự đặt block. `/bt` không thay thế mọi lệnh `#` của bản gốc.
- Xem `meteor_lite/README.md`, `baritone_lite/README.md` để tra lệnh và `LITE-COVERAGE.csv` để xem đối chiếu từng tên đăng ký. Các liên hệ tính năng chỉ là gần đúng, không phải tương đương 1:1.

## Kiểm tra

```sh
rustc --edition=2021 --test tests/lite/smoke.rs -o /tmp/lite-smoke
/tmp/lite-smoke --test-threads=1
diff -qr meteor_lite native-mods/meteor_lite
diff -qr baritone_lite native-mods/baritone_lite
```

22 bài kiểm thử logic với Game mô phỏng, bao gồm các test sẵn có của hai mod. Đã kiểm tra khai báo mixin và bước `tools/ios_native_mods.py fetch` cho hai bundle nội bộ. Chưa chạy `horizon-mixins apply`, chưa compile toàn bộ Horizon (yêu cầu Rust 1.95, môi trường kiểm thử là 1.85.1), chưa build Xcode/IPA hoặc kiểm tra thao tác thực trên iPhone. Nếu build lỗi, cần log bước stage hoặc lỗi Rust đầu tiên của job ipa để xác định chính xác.

# Meteor Lite 0.4.0

Bật/tắt trong Options > Mods > Meteor Lite, hoặc gõ `/meteor` (liệt kê) và `/meteor <module>`.

HUD: Active modules, FPS, CPS, Coordinates. Auto respawn.
Cơ thể: Fly, Speed, No fall, Noclip (thử nghiệm, dùng cờ spectator).
Ore ESP: viền quặng trong 24 block, nhìn xuyên tường.
`/meteor fly-speed 1..20` (mặc định 3), `/meteor speed 1..20` (mặc định 1.6).

Chỉ dành cho map riêng / LAN của bạn: Fly, Speed, No fall, Noclip chạy ở phía client,
server có kiểm tra di chuyển sẽ kéo bạn lại. Trong sinh tồn một người chơi, server nội bộ
cũng có thể sửa vị trí; nếu bị kéo lại hãy đổi sang creative.
Chưa có: Nuker, Auto tool, Auto eat, Xray thật, Fullbright (game chưa lộ hook để làm).

## 0.4.0
New modules (all off by default, switch in Options > Mods or `/meteor <key>`):
- ESP: portal-esp, tech-esp (redstone), trap-esp, sculk-esp, special-esp (beacon, anvil, enchanting table...), geode-esp, bed-esp, debris-esp, web-esp, rail-esp, obsidian-esp, dungeon-esp, fortress-esp, treasure-esp (gold), lava-esp
- Movement: jetpack (hold jump to climb), hover, low-gravity, glide, auto-walk, auto-sprint, auto-jump, auto-sneak, auto-mine, auto-attack
- HUD: direction, pitch, nether-coords, chunk, block-under, looking-at, speed-hud, odometer, session, low-y
- Marks: waypoint (`/meteor waypoint [set|clear]`), death-point (drawn with a line and a pillar, distance on the HUD)
- Commands: `/meteor coords`, `nether`, `face <n|s|e|w>`, `look <down|up|level>`, `reset`, `preset <cave|explore|travel|loot>`

## 0.3.0
- Noclip and Fly: hold Left Shift to go down.
- New modules: Chest ESP, Spawner ESP (spawners, vaults, end portal), Tracers (lines to the nearest ESP blocks), Search.
- `/meteor search <block>` (e.g. `/meteor search glass`), `/meteor esp-radius 4..40`.

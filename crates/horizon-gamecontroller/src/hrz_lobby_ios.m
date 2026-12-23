#import <UIKit/UIKit.h>
#import <stdatomic.h>
#import <stdbool.h>

static _Atomic(bool) hrz_play = false;
static UIView *hrz_overlay;
static id hrz_controller;

@interface HRZLobby : NSObject
@property(nonatomic, strong) UILabel *heading;
@property(nonatomic, strong) UILabel *detail;
@property(nonatomic, strong) UIButton *play;
@property(nonatomic, strong) NSArray<UIButton *> *tabs;
- (void)select:(UIButton *)sender;
- (void)playGame:(UIButton *)sender;
@end
@implementation HRZLobby
- (void)select:(UIButton *)sender {
    NSInteger n = sender.tag;
    NSArray *titles = @[@"Play", @"Mods", @"Resource Pack", @"Shaders", @"Installed", @"Settings", @"Skins"];
    NSArray *details = @[
        @"Sẵn sàng mở Minecraft. Nhấn Play để tiếp tục.",
        @"Quản lý mod trong game. Danh mục launcher iOS chưa được tích hợp.",
        @"Quản lý resource pack trong game. Trang launcher đang phát triển.",
        @"Cài đặt shader trong game. Trang launcher đang phát triển.",
        @"Danh sách nội dung đã cài trong game. Trang launcher đang phát triển.",
        @"Cài đặt được mở trong game. Trang launcher đang phát triển.",
        @"Chỉnh skin trong game. Trang launcher đang phát triển."
    ];
    if (n < 0 || n >= (NSInteger)titles.count) return;
    self.heading.text = titles[n]; self.detail.text = details[n]; self.play.hidden = n != 0;
    for (UIButton *tab in self.tabs) tab.backgroundColor = tab == sender ? [UIColor colorWithRed:.31 green:.23 blue:.49 alpha:1] : UIColor.clearColor;
}
- (void)playGame:(UIButton *)sender { (void)sender; atomic_store(&hrz_play, true); }
@end

static UILabel *label(NSString *text, CGFloat size, UIColor *color) {
    UILabel *v = [UILabel new]; v.text = text; v.textColor = color;
    v.font = [UIFont systemFontOfSize:size weight:UIFontWeightSemibold]; v.translatesAutoresizingMaskIntoConstraints = NO;
    return v;
}
static UIButton *button(NSString *text) {
    UIButton *b = [UIButton buttonWithType:UIButtonTypeSystem]; b.translatesAutoresizingMaskIntoConstraints = NO;
    [b setTitle:text forState:UIControlStateNormal]; [b setTitleColor:UIColor.whiteColor forState:UIControlStateNormal];
    b.titleLabel.font = [UIFont systemFontOfSize:14 weight:UIFontWeightSemibold]; b.layer.cornerRadius = 14;
    return b;
}

// Must be called on the main thread after winit has created a window.
bool hrz_lobby_show(void) {
    if (hrz_overlay) return true;
    UIWindow *window = nil;
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class] || scene.activationState != UISceneActivationStateForegroundActive) continue;
        for (UIWindow *candidate in ((UIWindowScene *)scene).windows) if (candidate.isKeyWindow) { window = candidate; break; }
        if (window) break;
    }
    if (!window) return false;
    UIView *base = window.rootViewController.view;
    if (!base) return false;
    HRZLobby *controller = [HRZLobby new];
    UIView *overlay = [[UIView alloc] initWithFrame:base.bounds];
    overlay.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    overlay.backgroundColor = [UIColor colorWithRed:.08 green:.065 blue:.12 alpha:1];
    [base addSubview:overlay];
    UILabel *brand = label(@"hrzbikini", 17, UIColor.whiteColor); [overlay addSubview:brand];
    UIStackView *menu = [[UIStackView alloc] init]; menu.axis = UILayoutConstraintAxisVertical; menu.spacing = 3; menu.distribution = UIStackViewDistributionFillEqually; menu.translatesAutoresizingMaskIntoConstraints = NO; [overlay addSubview:menu];
    NSMutableArray *tabs = [NSMutableArray array];
    NSArray *titles = @[@"Play", @"Mods", @"Resource Pack", @"Shaders", @"Installed", @"Settings", @"Skins"];
    for (NSInteger i = 0; i < (NSInteger)titles.count; i++) {
        UIButton *tab = button(titles[i]); tab.tag = i; [tab addTarget:controller action:@selector(select:) forControlEvents:UIControlEventTouchUpInside]; [menu addArrangedSubview:tab]; [tabs addObject:tab];
    }
    UILabel *heading = label(@"Play", 24, UIColor.whiteColor); [overlay addSubview:heading];
    UILabel *detail = label(@"", 14, [UIColor colorWithWhite:.75 alpha:1]); detail.numberOfLines = 0; [overlay addSubview:detail];
    UIButton *play = button(@"Play"); play.backgroundColor = [UIColor colorWithRed:.62 green:.48 blue:.93 alpha:1]; [play addTarget:controller action:@selector(playGame:) forControlEvents:UIControlEventTouchUpInside]; [overlay addSubview:play];
    UILayoutGuide *safe = overlay.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [brand.topAnchor constraintEqualToAnchor:safe.topAnchor constant:12], [brand.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor constant:12],
        [menu.topAnchor constraintEqualToAnchor:brand.bottomAnchor constant:12], [menu.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor constant:4], [menu.widthAnchor constraintEqualToConstant:130], [menu.bottomAnchor constraintLessThanOrEqualToAnchor:safe.bottomAnchor constant:-8], [menu.heightAnchor constraintLessThanOrEqualToConstant:350], [menu.heightAnchor constraintEqualToAnchor:safe.heightAnchor multiplier:.72],
        [heading.topAnchor constraintEqualToAnchor:brand.bottomAnchor constant:18], [heading.leadingAnchor constraintEqualToAnchor:menu.trailingAnchor constant:18], [heading.trailingAnchor constraintLessThanOrEqualToAnchor:safe.trailingAnchor constant:-10],
        [detail.topAnchor constraintEqualToAnchor:heading.bottomAnchor constant:12], [detail.leadingAnchor constraintEqualToAnchor:heading.leadingAnchor], [detail.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor constant:-18],
        [play.leadingAnchor constraintEqualToAnchor:heading.leadingAnchor], [play.topAnchor constraintEqualToAnchor:detail.bottomAnchor constant:18], [play.widthAnchor constraintEqualToConstant:120], [play.heightAnchor constraintEqualToConstant:42]
    ]];
    controller.heading = heading; controller.detail = detail; controller.play = play; controller.tabs = tabs; [controller select:tabs[0]];
    atomic_store(&hrz_play, false); hrz_controller = controller; hrz_overlay = overlay;
    return true;
}
bool hrz_lobby_take_play(void) { return atomic_exchange(&hrz_play, false); }
void hrz_lobby_hide(void) { [hrz_overlay removeFromSuperview]; hrz_overlay = nil; hrz_controller = nil; }

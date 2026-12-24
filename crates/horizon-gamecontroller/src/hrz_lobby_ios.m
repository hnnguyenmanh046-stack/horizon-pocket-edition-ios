#import <UIKit/UIKit.h>
#import <AVFoundation/AVFoundation.h>
#import <stdatomic.h>
#import <stdbool.h>
#import <string.h>
#import "hrz_lobby_art.h"

extern char *hrz_content_list(const char *kind);
extern char *hrz_content_toggle(const char *kind, const char *identifier, bool on);
extern void hrz_content_free(char *value);

static NSDictionary *content_reply(char *raw) {
    if (!raw) return @{@"ok": @NO, @"error": @"Không đọc được dữ liệu"};
    NSData *data = [[NSString stringWithUTF8String:raw] dataUsingEncoding:NSUTF8StringEncoding];
    hrz_content_free(raw);
    id result = data ? [NSJSONSerialization JSONObjectWithData:data options:0 error:nil] : nil;
    return [result isKindOfClass:NSDictionary.class] ? result : @{@"ok": @NO, @"error": @"Dữ liệu không hợp lệ"};
}

@interface HRZSwitch : UISwitch
@property(nonatomic, copy) NSString *identifier;
@property(nonatomic, copy) NSString *kind;
@end
@implementation HRZSwitch
@end

static _Atomic(bool) hrz_play = false;
static UIView *hrz_overlay;
static id hrz_controller;
static UIColor *rgb(CGFloat r, CGFloat g, CGFloat b) { return [UIColor colorWithRed:r green:g blue:b alpha:1]; }
static UILabel *text(NSString *s, CGFloat size, UIFontWeight weight, UIColor *color) {
    UILabel *l = [UILabel new]; l.text = s; l.textColor = color; l.font = [UIFont systemFontOfSize:size weight:weight]; return l;
}
static UIButton *action(NSString *title) {
    UIButton *b = [UIButton buttonWithType:UIButtonTypeSystem]; [b setTitle:title forState:UIControlStateNormal];
    [b setTitleColor:UIColor.whiteColor forState:UIControlStateNormal];
    b.titleLabel.font = [UIFont systemFontOfSize:13 weight:UIFontWeightSemibold]; b.layer.cornerRadius = 11;
    return b;
}
static UIImage *hrz_art(void) {
    static UIImage *image; static dispatch_once_t once;
    dispatch_once(&once, ^{ NSData *data = [[NSData alloc] initWithBase64EncodedString:HRZ_ART_BASE64 options:0]; image = [UIImage imageWithData:data]; });
    return image;
}

@interface HRZLobbyView : UIView <UIDocumentPickerDelegate>
@property(nonatomic, strong) UIView *sidebar;
@property(nonatomic, strong) UIView *divider;
@property(nonatomic, strong) UIImageView *avatar;
@property(nonatomic, strong) UILabel *brand;
@property(nonatomic, strong) UILabel *eyebrow;
@property(nonatomic, strong) UILabel *heading;
@property(nonatomic, strong) UILabel *detail;
@property(nonatomic, strong) UIView *card;
@property(nonatomic, strong) UIImageView *art;
@property(nonatomic, strong) UILabel *cardTitle;
@property(nonatomic, strong) UILabel *cardDetail;
@property(nonatomic, strong) UIButton *play;
@property(nonatomic, strong) NSArray<UIButton *> *tabs;
@property(nonatomic) NSInteger selected;
@property(nonatomic, strong) UIScrollView *contentList;
@property(nonatomic, strong) NSMutableArray<UIView *> *rows;
@property(nonatomic, strong) UILabel *listMessage;
@property(nonatomic, strong) AVQueuePlayer *videoPlayer;
@property(nonatomic, strong) AVPlayerLooper *videoLooper;
@property(nonatomic, strong) AVPlayerLayer *videoLayer;
@property(nonatomic, strong) UIView *videoShade;
@property(nonatomic) NSUInteger videoGeneration;
@property(nonatomic) BOOL importingVideo;
@property(nonatomic) BOOL importingJar;
@property(nonatomic, strong) UIDocumentPickerViewController *jarPicker;
- (void)selectTab:(UIButton *)sender;
- (void)playGame:(UIButton *)sender;
- (void)reloadContent;
- (void)changeSwitch:(HRZSwitch *)sender;
- (void)chooseVideo:(UIButton *)sender;
- (void)chooseJar:(UIButton *)sender;
- (void)importJarURL:(NSURL *)source;
- (void)removeVideo:(UIButton *)sender;
- (void)loadVideo;
- (void)stopVideo;
- (void)pauseVideo:(NSNotification *)note;
- (void)resumeVideo:(NSNotification *)note;
@end

@implementation HRZLobbyView
- (instancetype)initWithFrame:(CGRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    self.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.backgroundColor = rgb(.07,.055,.105);
    _videoShade = [UIView new]; _videoShade.userInteractionEnabled = NO; _videoShade.backgroundColor = [UIColor colorWithWhite:0 alpha:.55]; _videoShade.hidden = YES; [self addSubview:_videoShade];
    _sidebar = [UIView new]; _sidebar.backgroundColor = [rgb(.085,.068,.125) colorWithAlphaComponent:.88]; [self addSubview:_sidebar];
    _divider = [UIView new]; _divider.backgroundColor = rgb(.21,.17,.27); [self addSubview:_divider];
    _avatar = [[UIImageView alloc] initWithImage:hrz_art()]; _avatar.contentMode = UIViewContentModeScaleAspectFill; _avatar.clipsToBounds = YES; _avatar.layer.cornerRadius = 9; [self addSubview:_avatar];
    _brand = text(@"hrzbikini", 15, UIFontWeightBold, UIColor.whiteColor); [self addSubview:_brand];
    _eyebrow = text(@"H R Z   /   L A U N C H E R", 9, UIFontWeightBold, rgb(.67,.55,.86)); [self addSubview:_eyebrow];
    _heading = text(@"Play", 24, UIFontWeightBold, UIColor.whiteColor); [self addSubview:_heading];
    _detail = text(@"", 12, UIFontWeightRegular, rgb(.72,.69,.78)); _detail.numberOfLines = 0; [self addSubview:_detail];
    _card = [UIView new]; _card.backgroundColor = [rgb(.115,.09,.16) colorWithAlphaComponent:.90]; _card.layer.cornerRadius = 15; _card.clipsToBounds = YES; [self addSubview:_card];
    _art = [[UIImageView alloc] initWithImage:hrz_art()]; _art.contentMode = UIViewContentModeScaleAspectFill; _art.clipsToBounds = YES; _art.layer.cornerRadius = 12; [_card addSubview:_art];
    _cardTitle = text(@"Horizon", 21, UIFontWeightBold, UIColor.whiteColor); [_card addSubview:_cardTitle];
    _cardDetail = text(@"Sẵn sàng khám phá thế giới của bạn.", 12, UIFontWeightRegular, rgb(.72,.69,.78)); _cardDetail.numberOfLines = 0; [_card addSubview:_cardDetail];
    _play = action(@"▶   Play"); _play.backgroundColor = rgb(.52,.36,.82); [_play addTarget:self action:@selector(playGame:) forControlEvents:UIControlEventTouchUpInside]; [_card addSubview:_play];
    _contentList = [UIScrollView new]; _contentList.hidden = YES; _contentList.alwaysBounceVertical = YES; [self addSubview:_contentList];
    _rows = [NSMutableArray array];
    _listMessage = text(@"", 12, UIFontWeightRegular, rgb(.72,.69,.78)); _listMessage.numberOfLines = 0; [_contentList addSubview:_listMessage];
    NSArray *titles = @[@"Play", @"Mods", @"Resource Pack", @"Shaders", @"Installed", @"Settings", @"Skins"];
    NSArray *symbols = @[@"play.fill", @"square.stack.3d.up", @"square.stack", @"sparkles", @"tray.full", @"gearshape", @"person.crop.square"];
    NSMutableArray *tabs = [NSMutableArray array];
    for (NSInteger i=0; i<(NSInteger)titles.count; ++i) {
        UIButton *tab = action(titles[i]); tab.tag = i; tab.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
        tab.contentEdgeInsets = UIEdgeInsetsMake(0,10,0,4); tab.titleLabel.font = [UIFont systemFontOfSize:12 weight:UIFontWeightSemibold];
        UIImage *symbol = [UIImage systemImageNamed:symbols[i]];
        if (symbol) { [tab setImage:symbol forState:UIControlStateNormal]; tab.tintColor = rgb(.75,.67,.88); tab.imageEdgeInsets = UIEdgeInsetsMake(0,0,0,6); tab.titleEdgeInsets = UIEdgeInsetsMake(0,5,0,0); }
        [tab addTarget:self action:@selector(selectTab:) forControlEvents:UIControlEventTouchUpInside]; [self addSubview:tab]; [tabs addObject:tab];
    }
    _tabs = tabs;
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(pauseVideo:) name:UIApplicationDidEnterBackgroundNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(resumeVideo:) name:UIApplicationDidBecomeActiveNotification object:nil];
    [self selectTab:tabs[0]]; [self loadVideo]; return self;
}
- (void)selectTab:(UIButton *)sender {
    NSInteger n = sender.tag; if (n < 0 || n >= (NSInteger)self.tabs.count) return;
    NSArray *titles = @[@"Play", @"Mods", @"Resource Pack", @"Shaders", @"Installed", @"Settings", @"Skins"];
    NSArray *descriptions = @[@"Chào mừng trở lại", @"Danh mục mod", @"Gói tài nguyên", @"Đồ họa", @"Nội dung đã cài", @"Tùy chỉnh", @"Ngoại hình"];
    self.selected = n; self.heading.text = titles[n]; self.detail.text = descriptions[n];
    self.cardTitle.text = n == 0 ? @"Horizon" : titles[n];
    self.cardDetail.text = n == 0 ? @"Sẵn sàng khám phá thế giới của bạn." : @"Trang này chưa được tích hợp. Hãy quản lý trong game sau khi nhấn Play.";
    self.play.hidden = n != 0;
    BOOL listPage = n >= 1 && n <= 6;
    self.card.hidden = listPage; self.contentList.hidden = !listPage;
    if (listPage) [self reloadContent];
    if (!UIAccessibilityIsReduceMotionEnabled()) {
        UIView *content = listPage ? self.contentList : self.card;
        content.alpha = 0.0; content.transform = CGAffineTransformMakeTranslation(0, 8);
        [UIView animateWithDuration:0.25 delay:0 options:UIViewAnimationOptionBeginFromCurrentState|UIViewAnimationOptionAllowUserInteraction animations:^{ content.alpha=1.0; content.transform=CGAffineTransformIdentity; } completion:nil];
    }
    for (UIButton *tab in self.tabs) tab.backgroundColor = tab == sender ? rgb(.28,.21,.43) : UIColor.clearColor;
    [self setNeedsLayout];
}
- (void)playGame:(UIButton *)sender { (void)sender; atomic_store(&hrz_play, true); }
- (void)reloadContent {
    for (UIView *row in self.rows) [row removeFromSuperview]; [self.rows removeAllObjects];
    NSArray *kinds = @[@"", @"mods", @"packs", @"shaders", @"installed", @"settings", @"skins"];
    NSString *kind = kinds[self.selected];
    NSDictionary *result = content_reply(hrz_content_list(kind.UTF8String));
    BOOL loaded = [result[@"ok"] boolValue];
    if (!loaded && self.selected != 5 && self.selected != 1) { self.listMessage.text = result[@"error"] ?: @"Không tải được danh sách"; [self setNeedsLayout]; return; }
    NSArray *items = loaded && [result[@"data"] isKindOfClass:NSArray.class] ? result[@"data"] : @[];
    NSArray *emptyMessages = @[@"", @"Không có mod tích hợp trong app.", @"Chưa có pack. Thêm vào resourcepacks bằng Files.", @"Chưa có shader. Thêm vào shaderpacks bằng Files.", @"Chưa có nội dung cài đặt.", @"Không có cài đặt.", @"Chưa có skin PNG. Thêm vào skins bằng Files."];
    self.listMessage.text = items.count ? (self.selected == 6 ? @"Skin chỉ thay trong game; không tự tải lên tài khoản." : @"Đã cài trong máy. Thay đổi có hiệu lực khi nhấn Play.") : emptyMessages[self.selected];
    if (!loaded) self.listMessage.text = result[@"error"] ?: @"Không tải được cài đặt game.";
    if (self.selected == 1) {
        UIButton *import = action(@"＋  Thêm JAR từ Tệp (chưa chạy được)");
        import.tag = 103; import.backgroundColor = rgb(.19,.14,.27);
        import.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
        import.contentEdgeInsets = UIEdgeInsetsMake(0,12,0,4);
        [import addTarget:self action:@selector(chooseJar:) forControlEvents:UIControlEventTouchUpInside];
        [self.contentList addSubview:import]; [self.rows addObject:import];
        self.listMessage.text = loaded ? @"JAR chỉ được lưu; chưa có Fabric/Java trong game." : @"Không tải được mod HRZ. JAR chỉ được lưu, chưa chạy.";
        NSURL *support = [[[NSFileManager defaultManager] URLsForDirectory:NSApplicationSupportDirectory inDomains:NSUserDomainMask] firstObject];
        NSURL *dir = [support URLByAppendingPathComponent:@"HRZ/PendingJavaMods" isDirectory:YES];
        NSArray<NSURL *> *files = [[NSFileManager defaultManager] contentsOfDirectoryAtURL:dir includingPropertiesForKeys:nil options:NSDirectoryEnumerationSkipsHiddenFiles error:nil] ?: @[];
        for (NSURL *url in [files sortedArrayUsingComparator:^NSComparisonResult(NSURL *a, NSURL *b) { return [a.lastPathComponent compare:b.lastPathComponent]; }]) {
            if (![url.pathExtension.lowercaseString isEqualToString:@"jar"]) continue;
            NSString *filename = url.lastPathComponent;
            NSRange marker = [filename rangeOfString:@"--"];
            NSString *display = marker.location == NSNotFound ? filename : [filename substringFromIndex:marker.location + marker.length];
            UILabel *label = text([NSString stringWithFormat:@"JAR lưu tạm: %@ (chưa chạy)", display], 13, UIFontWeightRegular, UIColor.whiteColor);
            label.tag = 103; label.backgroundColor = rgb(.115,.09,.16); label.layer.cornerRadius = 12; label.clipsToBounds = YES;
            label.lineBreakMode = NSLineBreakByTruncatingMiddle;
            [self.contentList addSubview:label]; [self.rows addObject:label];
        }
    }
    if (self.selected == 5) {
        for (NSArray *entry in @[@[@"Chọn video nền", NSStringFromSelector(@selector(chooseVideo:))], @[@"Xóa video nền", NSStringFromSelector(@selector(removeVideo:))]]) {
            UIButton *row = action(entry[0]); row.tag = 103; row.backgroundColor = rgb(.19,.14,.27); row.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
            row.contentEdgeInsets = UIEdgeInsetsMake(0,12,0,4); [row addTarget:self action:NSSelectorFromString(entry[1]) forControlEvents:UIControlEventTouchUpInside];
            [self.contentList addSubview:row]; [self.rows addObject:row];
        }
        UIView *row = [UIView new]; row.backgroundColor = rgb(.115,.09,.16); row.layer.cornerRadius = 12;
        UILabel *name = text(@"Âm thanh video", 13, UIFontWeightSemibold, UIColor.whiteColor); name.tag = 101; [row addSubview:name];
        HRZSwitch *sw = [HRZSwitch new]; sw.identifier = @"sound"; sw.kind = @"video"; sw.onTintColor = rgb(.52,.36,.82); sw.on = [[NSUserDefaults standardUserDefaults] boolForKey:@"hrz.lobby.videoSound"]; sw.tag = 102;
        [sw addTarget:self action:@selector(changeSwitch:) forControlEvents:UIControlEventValueChanged]; [row addSubview:sw]; [self.contentList addSubview:row]; [self.rows addObject:row];
    }
    for (NSDictionary *item in items) {
        if (![item isKindOfClass:NSDictionary.class] || ![item[@"id"] isKindOfClass:NSString.class]) continue;
        UIView *row = [UIView new]; row.backgroundColor = rgb(.115,.09,.16); row.layer.cornerRadius = 12;
        NSString *itemKind = [item[@"kind"] isKindOfClass:NSString.class] ? item[@"kind"] : kind;
        NSString *display = self.selected == 4 ? [NSString stringWithFormat:@"%@  ·  %@", itemKind.uppercaseString, item[@"id"]] : item[@"id"];
        UILabel *name = text(display, 13, UIFontWeightSemibold, UIColor.whiteColor); name.tag = 101; name.lineBreakMode = NSLineBreakByTruncatingMiddle; [row addSubview:name];
        HRZSwitch *sw = [HRZSwitch new]; sw.identifier = item[@"id"]; sw.kind = itemKind; sw.onTintColor = rgb(.52,.36,.82); sw.on = [item[@"enabled"] boolValue]; sw.tag = 102;
        [sw addTarget:self action:@selector(changeSwitch:) forControlEvents:UIControlEventValueChanged]; [row addSubview:sw]; [self.contentList addSubview:row]; [self.rows addObject:row];
    }
    [self setNeedsLayout];
}
- (void)changeSwitch:(HRZSwitch *)sender {
    if ([sender.kind isEqualToString:@"video"]) {
        [[NSUserDefaults standardUserDefaults] setBool:sender.on forKey:@"hrz.lobby.videoSound"];
        self.videoPlayer.muted = !sender.on;
        self.listMessage.text = sender.on ? @"Video nền: đã bật âm thanh." : @"Video nền: đã tắt âm thanh.";
        return;
    }
    NSDictionary *result = content_reply(hrz_content_toggle(sender.kind.UTF8String, sender.identifier.UTF8String, sender.on));
    if (![result[@"ok"] boolValue]) { sender.on = !sender.on; self.listMessage.text = result[@"error"] ?: @"Không lưu được thay đổi"; }
    else if ([sender.kind isEqualToString:@"shaders"] || [sender.kind isEqualToString:@"skins"]) { [self reloadContent]; self.listMessage.text = @"Đã lưu. Thay đổi có hiệu lực khi nhấn Play."; }
    else { self.listMessage.text = @"Đã lưu. Thay đổi có hiệu lực khi nhấn Play."; }
}

- (NSURL *)videoDirectory {
    NSURL *support = [[[NSFileManager defaultManager] URLsForDirectory:NSApplicationSupportDirectory inDomains:NSUserDomainMask] firstObject];
    return [support URLByAppendingPathComponent:@"Starling/LobbyBackground" isDirectory:YES];
}
- (NSURL *)savedVideoURL {
    NSString *name = [[NSUserDefaults standardUserDefaults] stringForKey:@"hrz.lobby.videoFile"];
    if (!name.length || ![name.lastPathComponent isEqualToString:name] || [name isEqualToString:@"."] || [name isEqualToString:@".."]) return nil;
    NSURL *url = [[self videoDirectory] URLByAppendingPathComponent:name isDirectory:NO];
    return [[NSFileManager defaultManager] fileExistsAtPath:url.path] ? url : nil;
}
- (void)loadVideo {
    [self.videoPlayer pause]; self.videoLooper = nil; self.videoPlayer = nil;
    [self.videoLayer removeFromSuperlayer]; self.videoLayer = nil; self.videoShade.hidden = YES;
    NSURL *url = [self savedVideoURL]; if (!url) return;
    AVPlayerItem *item = [AVPlayerItem playerItemWithURL:url];
    AVQueuePlayer *player = [AVQueuePlayer queuePlayerWithItems:@[]];
    player.muted = ![[NSUserDefaults standardUserDefaults] boolForKey:@"hrz.lobby.videoSound"];
    self.videoPlayer = player; self.videoLooper = [AVPlayerLooper playerLooperWithPlayer:player templateItem:item];
    self.videoLayer = [AVPlayerLayer playerLayerWithPlayer:player]; self.videoLayer.videoGravity = AVLayerVideoGravityResizeAspectFill;
    self.videoLayer.frame = self.bounds; [self.layer insertSublayer:self.videoLayer atIndex:0];
    self.videoShade.hidden = NO; [player play]; [self setNeedsLayout];
}
- (void)stopVideo {
    self.videoGeneration++; [[NSNotificationCenter defaultCenter] removeObserver:self];
    [self.videoPlayer pause]; [self.videoPlayer removeAllItems]; self.videoLooper = nil; self.videoPlayer = nil;
    [self.videoLayer removeFromSuperlayer]; self.videoLayer = nil; self.videoShade.hidden = YES;
}
- (void)pauseVideo:(NSNotification *)note { (void)note; [self.videoPlayer pause]; }
- (void)resumeVideo:(NSNotification *)note { (void)note; if (self.window) [self.videoPlayer play]; }
- (void)chooseVideo:(UIButton *)sender {
    (void)sender;
    if (self.importingVideo) { self.listMessage.text = @"Đang nhập video, vui lòng đợi."; return; }
    UIViewController *presenter = self.window.rootViewController;
    while (presenter.presentedViewController) presenter = presenter.presentedViewController;
    if (!presenter) { self.listMessage.text = @"Không mở được Files."; return; }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    UIDocumentPickerViewController *picker = [[UIDocumentPickerViewController alloc] initWithDocumentTypes:@[@"public.movie"] inMode:UIDocumentPickerModeImport];
#pragma clang diagnostic pop
    picker.delegate = self; picker.allowsMultipleSelection = NO;
    [presenter presentViewController:picker animated:YES completion:nil];
}
- (void)chooseJar:(UIButton *)sender {
    (void)sender;
    if (self.importingJar) { self.listMessage.text = @"Đang lưu JAR, vui lòng đợi."; return; }
    UIViewController *presenter = self.window.rootViewController;
    while (presenter.presentedViewController) presenter = presenter.presentedViewController;
    if (!presenter) { self.listMessage.text = @"Không mở được Tệp."; return; }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    UIDocumentPickerViewController *picker = [[UIDocumentPickerViewController alloc] initWithDocumentTypes:@[@"public.data"] inMode:UIDocumentPickerModeImport];
#pragma clang diagnostic pop
    picker.delegate = self; picker.allowsMultipleSelection = NO; self.jarPicker = picker;
    [presenter presentViewController:picker animated:YES completion:nil];
}
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)controller { if (controller == self.jarPicker) self.jarPicker = nil; }
- (void)importJarURL:(NSURL *)source {
    if (self.importingJar) return;
    if (![source.pathExtension.lowercaseString isEqualToString:@"jar"]) { self.listMessage.text = @"Chỉ chọn file .jar."; return; }
    self.importingJar = YES; self.listMessage.text = @"Đang lưu JAR; chưa chạy mod…";
    NSURL *support = [[[NSFileManager defaultManager] URLsForDirectory:NSApplicationSupportDirectory inDomains:NSUserDomainMask] firstObject];
    NSURL *directory = [support URLByAppendingPathComponent:@"HRZ/PendingJavaMods" isDirectory:YES];
    NSString *base = source.lastPathComponent.stringByDeletingPathExtension;
    if (base.length > 80) base = [base substringToIndex:80];
    if (!base.length) base = @"mod";
    NSURL *destination = [directory URLByAppendingPathComponent:[NSString stringWithFormat:@"%@--%@.jar", NSUUID.UUID.UUIDString, base]];
    BOOL scoped = [source startAccessingSecurityScopedResource];
    __weak HRZLobbyView *weakSelf = self;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        NSFileManager *fm = NSFileManager.defaultManager; NSError *error = nil;
        [fm createDirectoryAtURL:directory withIntermediateDirectories:YES attributes:nil error:&error];
        if (!error) {
            NSFileCoordinator *coordinator = [[NSFileCoordinator alloc] initWithFilePresenter:nil];
            __block NSError *copyError = nil; __block BOOL copied = NO;
            [coordinator coordinateReadingItemAtURL:source options:NSFileCoordinatorReadingWithoutChanges error:&error byAccessor:^(NSURL *readURL) {
                NSNumber *size = nil;
                if (![readURL getResourceValue:&size forKey:NSURLFileSizeKey error:&copyError] || !size || size.unsignedLongLongValue > 64ULL*1024*1024 || size.unsignedLongLongValue < 4) {
                    if (!copyError) copyError = [NSError errorWithDomain:@"HRZJar" code:1 userInfo:@{NSLocalizedDescriptionKey:@"JAR không đọc được hoặc vượt 64 MB."}]; return;
                }
                NSFileHandle *handle = [NSFileHandle fileHandleForReadingFromURL:readURL error:&copyError];
                NSData *header = [handle readDataOfLength:4]; [handle closeFile];
                const unsigned char expected[] = {0x50,0x4b,0x03,0x04};
                if (!handle || header.length != 4 || memcmp(header.bytes, expected, 4) != 0) {
                    if (!copyError) copyError = [NSError errorWithDomain:@"HRZJar" code:2 userInfo:@{NSLocalizedDescriptionKey:@"File không có định dạng ZIP/JAR."}]; return;
                }
                copied = [fm copyItemAtURL:readURL toURL:destination error:&copyError];
            }];
            if (!error) error = copyError;
            if (!error && !copied) error = [NSError errorWithDomain:@"HRZJar" code:3 userInfo:@{NSLocalizedDescriptionKey:@"Không lưu được JAR."}];
            NSNumber *size = nil;
            if (!error && (![destination getResourceValue:&size forKey:NSURLFileSizeKey error:&error] || !size || size.unsignedLongLongValue > 64ULL*1024*1024)) {
                if (!error) error = [NSError errorWithDomain:@"HRZJar" code:1 userInfo:@{NSLocalizedDescriptionKey:@"JAR vượt 64 MB."}];
            }
        }
        if (scoped) [source stopAccessingSecurityScopedResource];
        if (error) [fm removeItemAtURL:destination error:nil];
        dispatch_async(dispatch_get_main_queue(), ^{
            HRZLobbyView *view = weakSelf; if (!view) return;
            view.importingJar = NO;
            if (view.selected == 1) {
                [view reloadContent];
                view.listMessage.text = error ? error.localizedDescription : @"Đã lưu JAR. Mod chưa chạy được trên HRZ.";
            }
        });
    });
}
- (void)documentPicker:(UIDocumentPickerViewController *)controller didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    NSURL *source = urls.firstObject;
    if (controller == self.jarPicker) { self.jarPicker = nil; if (source) [self importJarURL:source]; return; }
    if (!source || self.importingVideo) return;
    self.importingVideo = YES; NSUInteger generation = ++self.videoGeneration;
    self.listMessage.text = @"Đang nhập video…";
    NSURL *directory = [self videoDirectory];
    NSString *extension = source.pathExtension.lowercaseString;
    NSCharacterSet *notLetters = [[NSCharacterSet alphanumericCharacterSet] invertedSet];
    if (!extension.length || extension.length > 8 || [extension rangeOfCharacterFromSet:notLetters].location != NSNotFound) extension = @"mov";
    NSURL *destination = [directory URLByAppendingPathComponent:[NSString stringWithFormat:@"%@.%@", NSUUID.UUID.UUIDString, extension]];
    BOOL scoped = [source startAccessingSecurityScopedResource];
    __weak HRZLobbyView *weakSelf = self;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        NSFileManager *fm = NSFileManager.defaultManager; NSError *error = nil;
        [fm createDirectoryAtURL:directory withIntermediateDirectories:YES attributes:nil error:&error];
        if (!error) {
            NSFileCoordinator *coordinator = [[NSFileCoordinator alloc] initWithFilePresenter:nil];
            __block NSError *copyError = nil;
            __block BOOL copied = NO;
            [coordinator coordinateReadingItemAtURL:source options:NSFileCoordinatorReadingWithoutChanges error:&error byAccessor:^(NSURL *readURL) {
                NSNumber *size = nil;
                if (![readURL getResourceValue:&size forKey:NSURLFileSizeKey error:&copyError] || !size || size.unsignedLongLongValue > 256ULL * 1024 * 1024) {
                    if (!copyError) copyError = [NSError errorWithDomain:@"HRZVideo" code:1 userInfo:@{NSLocalizedDescriptionKey:@"Video vượt giới hạn 256 MB hoặc không đọc được kích thước."}];
                    return;
                }
                copied = [fm copyItemAtURL:readURL toURL:destination error:&copyError];
            }];
            if (!error) error = copyError;
            if (!error && !copied) error = [NSError errorWithDomain:@"HRZVideo" code:3 userInfo:@{NSLocalizedDescriptionKey:@"Không sao chép được video."}];
            NSNumber *copiedSize = nil;
            if (!error && (![destination getResourceValue:&copiedSize forKey:NSURLFileSizeKey error:&error] || !copiedSize || copiedSize.unsignedLongLongValue > 256ULL * 1024 * 1024)) {
                if (!error) error = [NSError errorWithDomain:@"HRZVideo" code:1 userInfo:@{NSLocalizedDescriptionKey:@"Video vượt giới hạn 256 MB."}];
            }
        }
        if (!error) {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
            AVURLAsset *asset = [AVURLAsset URLAssetWithURL:destination options:nil];
            CMTime duration = asset.duration;
            if (!asset.playable || [asset tracksWithMediaType:AVMediaTypeVideo].count == 0 || !CMTIME_IS_NUMERIC(duration) || CMTimeGetSeconds(duration) <= 0) error = [NSError errorWithDomain:@"HRZVideo" code:2 userInfo:@{NSLocalizedDescriptionKey:@"iPhone không đọc được video này."}];
#pragma clang diagnostic pop
        }
        if (scoped) [source stopAccessingSecurityScopedResource];
        dispatch_async(dispatch_get_main_queue(), ^{
            HRZLobbyView *view = weakSelf;
            if (!view || view.videoGeneration != generation || error) {
                [fm removeItemAtURL:destination error:nil];
                if (view && view.videoGeneration == generation) { view.importingVideo = NO; if (view.selected == 5) view.listMessage.text = error.localizedDescription ?: @"Không nhập được video."; }
                return;
            }
            NSURL *old = [view savedVideoURL];
            [[NSUserDefaults standardUserDefaults] setObject:destination.lastPathComponent forKey:@"hrz.lobby.videoFile"];
            view.importingVideo = NO; [view loadVideo];
            if (old && ![old isEqual:destination]) [fm removeItemAtURL:old error:nil];
            if (view.selected == 5) view.listMessage.text = @"Đã lưu video nền. Video phát lặp lại.";
        });
    });
}
- (void)removeVideo:(UIButton *)sender {
    (void)sender; self.videoGeneration++; self.importingVideo = NO;
    NSURL *old = [self savedVideoURL];
    [[NSUserDefaults standardUserDefaults] removeObjectForKey:@"hrz.lobby.videoFile"];
    [self loadVideo]; if (old) [[NSFileManager defaultManager] removeItemAtURL:old error:nil];
    self.listMessage.text = @"Đã bỏ video nền, sảnh trở lại nền HRZ.";
}

- (void)layoutSubviews {
    [super layoutSubviews];
    self.videoLayer.frame = self.bounds;
    self.videoShade.frame = self.bounds;
    UIEdgeInsets safe = self.safeAreaInsets;
    CGFloat width = self.bounds.size.width, height = self.bounds.size.height;
    CGFloat left = safe.left, top = safe.top, availableW = MAX(0, width - safe.left - safe.right), availableH = MAX(0, height - safe.top - safe.bottom);
    BOOL compact = availableW < 530;
    CGFloat side = compact ? 110 : 145;
    side = MIN(side, availableW * .38);
    self.sidebar.frame = CGRectMake(left, top, side, availableH);
    self.divider.frame = CGRectMake(left + side, top + 12, 1, MAX(0, availableH - 24));
    CGFloat avatar = compact ? 26 : 30;
    self.avatar.frame = CGRectMake(left + 10, top + 12, avatar, avatar);
    self.brand.frame = CGRectMake(left + 14 + avatar, top + 12, MAX(0, side - avatar - 19), avatar);
    self.brand.font = [UIFont systemFontOfSize:compact ? 11 : 14 weight:UIFontWeightBold];
    CGFloat menuY = top + 58, menuH = MAX(0, availableH - 66);
    CGFloat step = MIN(compact ? 49 : 43, menuH / 7.0);
    for (NSInteger i=0; i<(NSInteger)self.tabs.count; ++i) self.tabs[i].frame = CGRectMake(left + 5, menuY + i * step, MAX(0,side - 10), MAX(0,step - 4));
    CGFloat x = left + side + (compact ? 14 : 24), w = MAX(0, width - safe.right - x - (compact ? 12 : 24));
    self.eyebrow.frame = CGRectMake(x, top + 13, w, 14);
    self.heading.frame = CGRectMake(x, top + 31, w, 30);
    self.detail.frame = CGRectMake(x, top + 63, w, 32);
    CGFloat cardY = top + 105, cardH = MIN(compact ? 290 : 250, MAX(0,height - safe.bottom - cardY - 16));
    self.card.frame = CGRectMake(x, cardY, w, cardH);
    self.contentList.frame = CGRectMake(x, cardY, w, MAX(0,height - safe.bottom - cardY - 10));
    self.listMessage.frame = CGRectMake(2,0,w,50);
    CGFloat rowY=55;
    for (UIView *row in self.rows) {
        row.frame=CGRectMake(0,rowY,w,52);
        if (row.tag != 103) { UISwitch *sw=(UISwitch *)[row viewWithTag:102]; UILabel *name=(UILabel *)[row viewWithTag:101];
            sw.frame=CGRectMake(MAX(0,w-62),10,51,31); name.frame=CGRectMake(12,0,MAX(0,w-80),52); }
        rowY+=59;
    }
    self.contentList.contentSize=CGSizeMake(w,MAX(rowY,self.contentList.bounds.size.height+1));
    CGFloat pad = 14, artSide = MIN(compact ? 90 : 155, MAX(0, MIN(cardH - 2*pad, w * (compact ? .42 : .34))));
    self.art.frame = CGRectMake(pad, pad, artSide, artSide);
    CGFloat tx = pad + artSide + 14, tw = MAX(0, w - tx - pad);
    self.cardTitle.font = [UIFont systemFontOfSize:compact ? 16 : 21 weight:UIFontWeightBold];
    self.cardTitle.frame = CGRectMake(tx, pad + 2, tw, 28);
    self.cardDetail.frame = CGRectMake(tx, pad + 34, tw, compact ? 78 : 48);
    CGFloat playY = MAX(pad + artSide + 12, cardH - 54);
    self.play.frame = CGRectMake(pad, MIN(playY, MAX(pad,cardH - 48)), MIN(145, MAX(0,w-2*pad)), 38);
}
@end

bool hrz_lobby_show(void) {
    if (hrz_overlay) return true;
    UIWindow *window = nil;
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class] || scene.activationState != UISceneActivationStateForegroundActive) continue;
        for (UIWindow *candidate in ((UIWindowScene *)scene).windows) if (candidate.isKeyWindow) { window = candidate; break; }
        if (window) break;
    }
    if (!window) return false;
    UIView *base = window.rootViewController.view; if (!base) return false;
    HRZLobbyView *view = [[HRZLobbyView alloc] initWithFrame:base.bounds]; [base addSubview:view];
    if (!UIAccessibilityIsReduceMotionEnabled()) {
        view.avatar.transform = CGAffineTransformIdentity;
        [UIView animateWithDuration:2.2 delay:0 options:UIViewAnimationOptionRepeat|UIViewAnimationOptionAutoreverse|UIViewAnimationOptionAllowUserInteraction animations:^{ view.avatar.transform=CGAffineTransformMakeTranslation(0,-3); } completion:nil];
    }
    atomic_store(&hrz_play, false); hrz_controller = view; hrz_overlay = view; return true;
}
bool hrz_lobby_take_play(void) { return atomic_exchange(&hrz_play, false); }
void hrz_lobby_hide(void) { [(HRZLobbyView *)hrz_overlay stopVideo]; [hrz_overlay removeFromSuperview]; hrz_overlay = nil; hrz_controller = nil; }

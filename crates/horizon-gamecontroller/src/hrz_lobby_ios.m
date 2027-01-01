#import <UIKit/UIKit.h>
#import <AVFoundation/AVFoundation.h>
#import <AudioToolbox/AudioToolbox.h>
#import <SceneKit/SceneKit.h>
#import <stdatomic.h>
#import <stdbool.h>
#import <string.h>
#import <math.h>
#import "hrz_lobby_art.h"

extern char *hrz_skin_face(void);
extern char *hrz_account_status(void);
extern char *hrz_account_profiles(void);
extern bool hrz_account_select(const char *key);
extern bool hrz_account_signout(void);
extern void hrz_account_microsoft(void);
extern bool hrz_account_ely(const char *username, const char *password, const char *otp);
extern void hrz_account_cancel(void);
extern bool hrz_account_offline(const char *name);
extern char *hrz_content_list(const char *kind);
extern char *hrz_content_import(const char *kind, const char *source);
extern char *hrz_modrinth_install(const char *kind, const char *project, const char *version);
extern char *hrz_content_toggle(const char *kind, const char *identifier, bool on);
extern void hrz_content_free(char *value);

static NSString *hrz_tr(NSString *vi, NSString *en);
// Rust returns stable diagnostic text. Keep the specific failure visible in either language.
static NSString *hrz_content_error(NSString *error) {
    if (![error isKindOfClass:NSString.class]) return hrz_tr(@"Không đọc được dữ liệu", @"Could not read data");
    NSDictionary *translations = @{
        @"Mã dự án hoặc phiên bản không hợp lệ":@"Invalid project or version ID",
        @"Không tải được thông tin phiên bản Modrinth":@"Could not download Modrinth version information",
        @"Không đọc được thông tin phiên bản":@"Could not read version information",
        @"Thông tin phiên bản quá lớn":@"Version information is too large",
        @"Thông tin phiên bản không hợp lệ":@"Invalid version information",
        @"Không đọc được phiên bản":@"Could not read version",
        @"Mod cần thư viện phụ thuộc; tự động cài dependency chưa hoàn thành":@"This mod requires dependencies; automatic installation is not yet supported",
        @"JAR vượt giới hạn 64 MiB":@"JAR exceeds the 64 MiB limit",
        @"Lỗi khi tải tệp":@"File download failed",
        @"Tệp quá lớn":@"File is too large",
        @"Tệp lớn hơn kích thước công bố":@"File is larger than advertised",
        @"Tệp tải chưa đủ kích thước":@"Downloaded file is incomplete",
        @"Mã SHA-512 không khớp; không cài tệp":@"File checksum does not match; installation cancelled",
        @"Không tải được tệp Modrinth":@"Could not download the Modrinth file",
        @"Lỗi đồng hồ":@"System clock error",
        @"Không tạo được thư mục tạm":@"Could not create a temporary directory",
        @"Không tạo được tệp tạm":@"Could not create a temporary file",
        @"Không ghi được tệp":@"Could not write the file",
        @"Không lưu được tệp":@"Could not save the file",
        @"Không mở được ZIP đã chép":@"Could not open the copied ZIP",
        @"ZIP bị hỏng hoặc thiếu danh mục tệp":@"ZIP is corrupt or missing its directory",
        @"ZIP rỗng hoặc có quá nhiều tệp":@"ZIP is empty or contains too many files",
        @"Mục trong ZIP không hợp lệ":@"Invalid ZIP entry",
        @"Tên mục ZIP không hợp lệ":@"Invalid ZIP entry name",
        @"ZIP chứa đường dẫn không an toàn":@"ZIP contains an unsafe path",
        @"ZIP chứa liên kết không được hỗ trợ":@"ZIP contains an unsupported link",
        @"Loại tệp không hỗ trợ":@"Unsupported file type",
        @"Tên tệp không hợp lệ":@"Invalid filename",
        @"Không đọc được tệp đã chọn":@"Could not read the selected file",
        @"Tệp quá lớn hoặc rỗng":@"File is empty or too large",
        @"Không đọc được ZIP":@"Could not read ZIP",
        @"Tệp không có đầu ZIP hợp lệ":@"File does not have a valid ZIP header",
        @"Không tạo được thư mục":@"Could not create the directory",
        @"Thư mục không hợp lệ":@"Invalid directory",
        @"Không chép được tệp":@"Could not copy the file",
        @"Tệp vượt giới hạn kích thước":@"File exceeds the size limit",
        @"Không thể lưu gói vào thư mục game":@"Could not save the pack to the game folder",
        @"Có quá nhiều tệp trùng tên":@"Too many files with the same name",
        @"Đang thử Fabric hoặc Java đang chạy; mở lại ứng dụng để thay đổi JAR":@"Fabric or Java is running; restart the app before changing JARs",
        @"Loại nội dung không hỗ trợ":@"Unsupported content type",
        @"Không cài được nội dung":@"Could not install content",
        @"Không nhập được tệp":@"Could not import the file",
        @"Không tìm thấy resource pack":@"Resource pack not found",
        @"Không tìm thấy shader":@"Shader not found",
        @"Tên shader không hợp lệ":@"Invalid shader name",
        @"Cài đặt không hỗ trợ":@"Unsupported setting",
        @"Mod không có trong bản app này":@"This mod is not present in this app",
        @"Dữ liệu không hợp lệ":@"Invalid data",
        @"Không đọc được dữ liệu":@"Could not read data"
    };
    return hrz_tr(error, translations[error] ?: error);
}

static NSDictionary *content_reply(char *raw) {
    if (!raw) return @{@"ok": @NO, @"error": hrz_content_error(@"Không đọc được dữ liệu")};
    NSData *data = [[NSString stringWithUTF8String:raw] dataUsingEncoding:NSUTF8StringEncoding];
    hrz_content_free(raw);
    id result = data ? [NSJSONSerialization JSONObjectWithData:data options:0 error:nil] : nil;
    if (![result isKindOfClass:NSDictionary.class]) return @{@"ok": @NO, @"error": hrz_content_error(@"Dữ liệu không hợp lệ")};
    if ([result[@"error"] isKindOfClass:NSString.class]) {
        NSMutableDictionary *localized = [result mutableCopy];
        localized[@"error"] = hrz_content_error(result[@"error"]);
        return localized;
    }
    return result;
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
// English by default. The stable setting identifiers are never translated.
static BOOL hrz_vietnamese(void) { return [NSUserDefaults.standardUserDefaults boolForKey:@"hrz.lobby.vietnamese"]; }
static NSString *hrz_tr(NSString *vi, NSString *en) { return hrz_vietnamese() ? vi : en; }
static NSString *hrz_setting_title(NSString *key) {
    if ([key isEqualToString:@"Render FPS thử nghiệm (F3, có thể nóng máy)"]) return hrz_tr(@"Giúp unlock FPS (thử nghiệm)", @"Help unlock FPS (experimental)");
    if (hrz_vietnamese()) return key;
    NSDictionary *names=@{
        @"Hiện skin của tôi (trên máy này)":@"Show my skin (on this device)",
        @"FPS Unlock 260 / 60 (bản beta không khuyến khích dùng)":@"FPS limit 260 / 60 (experimental)",
        @"Tiết kiệm pin":@"Battery saving",
        @"Giảm lag: độ phân giải động (bản beta không khuyến khích dùng)":@"Dynamic resolution (experimental)",
        @"Fabric Java (thử nghiệm, có thể lỗi)":@"Java Fabric (experimental)",
        @"Bridge Java vào game (bản beta không khuyến khích dùng)":@"Java game bridge (experimental)",
        @"RAM Java 512 / 256 MiB (bản beta không khuyến khích dùng)":@"Java RAM 512 / 256 MiB (experimental)"
    };
    return names[key] ?: key;
}
static UILabel *text(NSString *s, CGFloat size, UIFontWeight weight, UIColor *color) {
    UILabel *l = [UILabel new]; l.text = s; l.textColor = color; l.font = [UIFont systemFontOfSize:size weight:weight]; return l;
}
@interface HRZClickSound : NSObject
+ (instancetype)shared;
- (void)play:(id)sender;
@end
@implementation HRZClickSound
+ (instancetype)shared { static HRZClickSound *value; static dispatch_once_t once; dispatch_once(&once, ^{ value=[HRZClickSound new]; }); return value; }
- (void)play:(id)sender { (void)sender; if (![[NSUserDefaults standardUserDefaults] boolForKey:@"hrz.lobby.muteClicks"]) AudioServicesPlaySystemSound(1104); }
@end
static UIButton *action(NSString *title) {
    UIButton *b = [UIButton buttonWithType:UIButtonTypeSystem]; [b setTitle:title forState:UIControlStateNormal];
    [b addTarget:HRZClickSound.shared action:@selector(play:) forControlEvents:UIControlEventTouchUpInside];
    [b setTitleColor:UIColor.whiteColor forState:UIControlStateNormal];
    b.titleLabel.font = [UIFont systemFontOfSize:13 weight:UIFontWeightSemibold]; b.layer.cornerRadius = 11;
    return b;
}
static UIImage *hrz_art(void) {
    static UIImage *image; static dispatch_once_t once;
    dispatch_once(&once, ^{ NSData *data = [[NSData alloc] initWithBase64EncodedString:HRZ_ART_BASE64 options:0]; image = [UIImage imageWithData:data]; });
    return image;
}

// Search-only Modrinth browser; installation requires a separately verified download path.
@interface HRZCatalogController : UIViewController <UITableViewDataSource, UITableViewDelegate, UISearchBarDelegate>
@property(nonatomic) NSInteger initialCategory;
@property(nonatomic,strong) UISegmentedControl *category;
@property(nonatomic,strong) UISearchBar *search;
@property(nonatomic,strong) UILabel *status;
@property(nonatomic,strong) UITableView *table;
@property(nonatomic,strong) NSArray<NSDictionary *> *results;
@property(nonatomic,strong) NSCache<NSString *, UIImage *> *iconCache;
@property(nonatomic,strong) NSMutableSet<NSString *> *iconsLoading;
@property(nonatomic,strong) NSURLSessionDataTask *task;
@property(nonatomic) NSUInteger generation;
@property(nonatomic) NSUInteger pageOffset;
@property(nonatomic,strong) UIButton *previousPage;
@property(nonatomic,strong) UIButton *nextPage;
@property(nonatomic) BOOL installing;
@end

@implementation HRZCatalogController
- (void)viewDidLoad {
    [super viewDidLoad];
    self.title=hrz_tr(@"Modrinth · duyệt nội dung", @"Modrinth · browse");
    // Keep the catalog readable and dark even when the device uses light appearance.
    self.overrideUserInterfaceStyle=UIUserInterfaceStyleDark;
    self.navigationController.overrideUserInterfaceStyle=UIUserInterfaceStyleDark;
    self.view.backgroundColor=UIColor.blackColor;
    self.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemDone target:self action:@selector(closeCatalog)];
    self.category=[[UISegmentedControl alloc] initWithItems:@[@"Mod",@"Pack",@"Shader"]];
    self.category.selectedSegmentIndex=MAX(0,MIN(2,self.initialCategory));
    [self.category addTarget:self action:@selector(searchCatalog) forControlEvents:UIControlEventValueChanged];
    self.search=[UISearchBar new]; self.search.placeholder=hrz_tr(@"Tìm nội dung trên Modrinth", @"Search Modrinth"); self.search.delegate=self;
    self.status=[UILabel new]; self.status.font=[UIFont systemFontOfSize:12]; self.status.numberOfLines=0;
    self.status.textColor=UIColor.secondaryLabelColor;
    self.table=[[UITableView alloc] initWithFrame:CGRectZero style:UITableViewStylePlain];
    self.table.backgroundColor=UIColor.blackColor;
    self.table.dataSource=self; self.table.delegate=self; self.table.rowHeight=68;
    self.results=@[];
    self.iconCache=[NSCache new]; self.iconCache.countLimit=100; self.iconCache.totalCostLimit=8*1024*1024; self.iconsLoading=[NSMutableSet set];
    self.previousPage=[UIButton buttonWithType:UIButtonTypeSystem]; [self.previousPage setTitle:hrz_tr(@"← Trước", @"← Previous") forState:UIControlStateNormal]; [self.previousPage addTarget:self action:@selector(previousResults) forControlEvents:UIControlEventTouchUpInside];
    self.nextPage=[UIButton buttonWithType:UIButtonTypeSystem]; [self.nextPage setTitle:hrz_tr(@"Tiếp →", @"Next →") forState:UIControlStateNormal]; [self.nextPage addTarget:self action:@selector(nextResults) forControlEvents:UIControlEventTouchUpInside];
    UIStackView *pages=[[UIStackView alloc] initWithArrangedSubviews:@[self.previousPage,self.nextPage]]; pages.distribution=UIStackViewDistributionFillEqually;
    UIStackView *stack=[[UIStackView alloc] initWithArrangedSubviews:@[self.category,self.search,self.status,self.table,pages]];
    stack.axis=UILayoutConstraintAxisVertical; stack.spacing=8; stack.translatesAutoresizingMaskIntoConstraints=NO;
    [self.view addSubview:stack]; UILayoutGuide *safe=self.view.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [stack.topAnchor constraintEqualToAnchor:safe.topAnchor constant:8],
        [stack.bottomAnchor constraintEqualToAnchor:safe.bottomAnchor constant:-4],
        [stack.leadingAnchor constraintEqualToAnchor:safe.leadingAnchor constant:12],
        [stack.trailingAnchor constraintEqualToAnchor:safe.trailingAnchor constant:-12]
    ]];
    [self searchCatalog];
}
- (void)closeCatalog { self.generation++; [self.task cancel]; [self dismissViewControllerAnimated:YES completion:nil]; }
- (void)searchBarSearchButtonClicked:(UISearchBar *)bar { [bar resignFirstResponder]; [self searchCatalog]; }
- (void)searchCatalog { self.pageOffset=0; [self searchPage]; }
- (void)previousResults { if(self.pageOffset>=20) { self.pageOffset-=20; [self searchPage]; } }
- (void)nextResults { if(self.nextPage.enabled && self.pageOffset<=9980) { self.pageOffset+=20; [self searchPage]; } }
- (void)searchPage {
    [self.task cancel]; NSUInteger request=++self.generation;
    self.previousPage.enabled=NO; self.nextPage.enabled=NO;
    NSArray *types=@[@"mod",@"resourcepack",@"shader"];
    NSInteger index=self.category.selectedSegmentIndex; if(index<0 || index>=types.count) return;
    NSString *type=types[index];
    // Browse all versions/loaders; compatibility is displayed at version selection,
    // and choosing a file is not evidence the mod can run on Horizon.
    NSMutableArray *facets=[NSMutableArray arrayWithArray:@[@[[NSString stringWithFormat:@"project_type:%@",type]]]];
    NSData *json=[NSJSONSerialization dataWithJSONObject:facets options:0 error:nil];
    NSString *encoded=json ? [[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding] : nil;
    if(!encoded) { self.status.text=hrz_tr(@"Không tạo được bộ lọc tìm kiếm.", @"Could not create the search filter."); return; }
    NSString *query=self.search.text ?: @"";
    if(query.length>120) { self.status.text=hrz_tr(@"Từ khóa quá dài (tối đa 120 ký tự).", @"Search query is too long (maximum 120 characters)."); return; }
    NSURLComponents *parts=[NSURLComponents componentsWithString:@"https://api.modrinth.com/v2/search"];
    parts.queryItems=@[[NSURLQueryItem queryItemWithName:@"query" value:query], [NSURLQueryItem queryItemWithName:@"facets" value:encoded], [NSURLQueryItem queryItemWithName:@"limit" value:@"20"], [NSURLQueryItem queryItemWithName:@"offset" value:[NSString stringWithFormat:@"%lu",(unsigned long)self.pageOffset]]];
    if(!parts.URL) { self.status.text=hrz_tr(@"Không tạo được yêu cầu tìm kiếm.", @"Could not create the search request."); return; }
    NSMutableURLRequest *req=[NSMutableURLRequest requestWithURL:parts.URL cachePolicy:NSURLRequestReloadIgnoringLocalCacheData timeoutInterval:20];
    [req setValue:@"HorizonPocketExperimental/0.1 (in-app Modrinth browser)" forHTTPHeaderField:@"User-Agent"];
    self.status.text=hrz_tr(@"Đang tìm tất cả phiên bản…", @"Searching all versions…"); self.results=@[]; [self.table reloadData];
    __weak HRZCatalogController *weakSelf=self;
    self.task=[NSURLSession.sharedSession dataTaskWithRequest:req completionHandler:^(NSData *data, NSURLResponse *response, NSError *error) {
        NSInteger code=[response isKindOfClass:NSHTTPURLResponse.class] ? ((NSHTTPURLResponse *)response).statusCode : 0;
        NSDictionary *object=nil;
        if(!error && code==200 && data && data.length<=512*1024) {
            id parsed=[NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
            if([parsed isKindOfClass:NSDictionary.class]) object=parsed;
        }
        NSArray *hits=[object[@"hits"] isKindOfClass:NSArray.class] ? object[@"hits"] : nil;
        NSMutableArray *valid=[NSMutableArray array];
        if(hits.count<=100) for(id hit in hits) {
            if(![hit isKindOfClass:NSDictionary.class] || ![hit[@"project_type"] isEqual:type]) continue;
            NSString *title=hit[@"title"], *author=hit[@"author"], *description=hit[@"description"], *project=hit[@"project_id"];
            if(![title isKindOfClass:NSString.class] || ![author isKindOfClass:NSString.class] || ![description isKindOfClass:NSString.class] || ![project isKindOfClass:NSString.class]) continue;
            if(title.length==0 || title.length>256 || author.length>128 || description.length>2048 || project.length==0 || project.length>64) continue;
            NSCharacterSet *invalid=[[NSCharacterSet characterSetWithCharactersInString:@"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"] invertedSet];
            if([project rangeOfCharacterFromSet:invalid].location!=NSNotFound) continue;
            NSString *icon=[hit[@"icon_url"] isKindOfClass:NSString.class] ? hit[@"icon_url"] : @"";
            NSURLComponents *iconParts=icon.length<=2048 ? [NSURLComponents componentsWithString:icon] : nil;
            if(![iconParts.scheme.lowercaseString isEqualToString:@"https"] || ![iconParts.host.lowercaseString isEqualToString:@"cdn.modrinth.com"] || iconParts.user || iconParts.password || iconParts.port) icon=@"";
            [valid addObject:@{@"title":title,@"author":author,@"description":description,@"project":project,@"type":type,@"icon":icon}];
        }
        dispatch_async(dispatch_get_main_queue(), ^{
            HRZCatalogController *view=weakSelf; if(!view || view.generation!=request) return;
            view.task=nil; view.results=valid; [view.table reloadData];
            view.previousPage.enabled=view.pageOffset>=20;
            view.nextPage.enabled=!error && code==200 && hits.count==20 && view.pageOffset<10000;
            if(error || code!=200 || !hits || hits.count>100) view.status.text=hrz_tr(@"Không tải được danh sách Modrinth. Hãy thử lại.", @"Could not load Modrinth results. Please try again.");
            else view.status.text=[NSString stringWithFormat:hrz_tr(@"%lu kết quả · mọi phiên bản. Cài file thử nghiệm; chưa hỗ trợ dependency.", @"%lu results · all versions. Experimental install; dependencies are not supported."),(unsigned long)valid.count];
        });
    }];
    [self.task resume];
}
- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section { (void)tableView;(void)section;return (NSInteger)self.results.count; }
- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    UITableViewCell *cell=[tableView dequeueReusableCellWithIdentifier:@"project"];
    if(!cell) cell=[[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"project"];
    NSDictionary *row=self.results[indexPath.row]; cell.textLabel.text=row[@"title"];
    cell.detailTextLabel.text=[NSString stringWithFormat:@"%@ · %@",row[@"author"],row[@"description"]];
    cell.detailTextLabel.numberOfLines=2; cell.accessoryType=UITableViewCellAccessoryDisclosureIndicator;
    NSString *icon=row[@"icon"]; cell.accessibilityIdentifier=row[@"project"];
    UIImage *cached=icon.length ? [self.iconCache objectForKey:icon] : nil;
    cell.imageView.image=cached ?: [UIImage systemImageNamed:@"shippingbox"];
    cell.imageView.contentMode=UIViewContentModeScaleAspectFit;
    if(icon.length && !cached && ![self.iconsLoading containsObject:icon]) {
        [self.iconsLoading addObject:icon]; __weak HRZCatalogController *weakSelf=self;
        NSMutableURLRequest *request=[NSMutableURLRequest requestWithURL:[NSURL URLWithString:icon] cachePolicy:NSURLRequestReturnCacheDataElseLoad timeoutInterval:15];
        [request setValue:@"HorizonPocketExperimental/0.1 (in-app Modrinth browser)" forHTTPHeaderField:@"User-Agent"];
        [[NSURLSession.sharedSession dataTaskWithRequest:request completionHandler:^(NSData *data, NSURLResponse *response, NSError *error) {
            NSURL *finalURL=response.URL;
            BOOL trusted=[finalURL.scheme.lowercaseString isEqualToString:@"https"] && [finalURL.host.lowercaseString isEqualToString:@"cdn.modrinth.com"];
            UIImage *image=(!error && trusted && data.length>0 && data.length<=512*1024) ? [UIImage imageWithData:data] : nil;
            if(image.size.width>1024 || image.size.height>1024 || image.size.width<1 || image.size.height<1) image=nil;
            if(image) {
                UIGraphicsBeginImageContextWithOptions(CGSizeMake(44,44), NO, 1);
                [image drawInRect:CGRectMake(0,0,44,44)]; image=UIGraphicsGetImageFromCurrentImageContext(); UIGraphicsEndImageContext();
            }
            dispatch_async(dispatch_get_main_queue(), ^{
                HRZCatalogController *view=weakSelf; if(!view) return; [view.iconsLoading removeObject:icon];
                if(!image) return;
                [view.iconCache setObject:image forKey:icon cost:(NSUInteger)(image.size.width*image.size.height*4)];
                for(UITableViewCell *visible in view.table.visibleCells) {
                    NSIndexPath *path=[view.table indexPathForCell:visible];
                    if(path && path.row<view.results.count && [view.results[path.row][@"icon"] isEqualToString:icon]) {visible.imageView.image=image; [visible setNeedsLayout];}
                }
            });
        }] resume];
    }
    return cell;
}
- (void)installRow:(NSDictionary *)row version:(NSString *)version {
    if (self.installing) return;
    self.installing=YES; self.status.text=hrz_tr(@"Đang tải, kiểm tra SHA-512 và cài…", @"Downloading, verifying SHA-512 and installing…");
    NSString *project=row[@"project"], *type=row[@"type"];
    __weak HRZCatalogController *weakSelf=self;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        NSDictionary *result=content_reply(hrz_modrinth_install(type.UTF8String,project.UTF8String,version.UTF8String));
        dispatch_async(dispatch_get_main_queue(), ^{
            HRZCatalogController *view=weakSelf; if(!view) return; view.installing=NO;
            view.status.text=[result[@"ok"] boolValue] ? hrz_tr(@"Đã cài file. Chưa đảm bảo mod chạy; hãy khởi động lại app.", @"File installed. Compatibility is not guaranteed; restart the app.") : (result[@"error"] ?: hrz_tr(@"Không tải được nội dung.", @"Could not download content."));
        });
    });
}
- (void)chooseVersionFor:(NSDictionary *)row {
    if (self.installing) return;
    [self.task cancel]; NSUInteger request=++self.generation;
    NSString *project=row[@"project"];
    NSURLComponents *parts=[NSURLComponents componentsWithString:[NSString stringWithFormat:@"https://api.modrinth.com/v2/project/%@/version",project]];
    parts.queryItems=@[[NSURLQueryItem queryItemWithName:@"include_changelog" value:@"false"]];
    if(!parts.URL) { self.status.text=hrz_tr(@"Không tạo được yêu cầu phiên bản.", @"Could not create version request."); return; }
    NSMutableURLRequest *req=[NSMutableURLRequest requestWithURL:parts.URL cachePolicy:NSURLRequestReloadIgnoringLocalCacheData timeoutInterval:20];
    [req setValue:@"HorizonPocketExperimental/0.1 (in-app Modrinth browser)" forHTTPHeaderField:@"User-Agent"];
    self.status.text=hrz_tr(@"Đang tải danh sách phiên bản…", @"Loading versions…");
    __weak HRZCatalogController *weakSelf=self;
    self.task=[NSURLSession.sharedSession dataTaskWithRequest:req completionHandler:^(NSData *data,NSURLResponse *response,NSError *error) {
        NSInteger code=[response isKindOfClass:NSHTTPURLResponse.class] ? ((NSHTTPURLResponse *)response).statusCode : 0;
        // Modrinth's project/version endpoint is not paginated. Keep the response
        // bounded while allowing larger projects with long release histories.
        id parsed=(!error && code==200 && data && data.length<=8*1024*1024) ? [NSJSONSerialization JSONObjectWithData:data options:0 error:nil] : nil;
        NSArray *versions=[parsed isKindOfClass:NSArray.class] ? parsed : nil;
        NSMutableArray *valid=[NSMutableArray array];
        NSCharacterSet *invalid=[[NSCharacterSet characterSetWithCharactersInString:@"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"] invertedSet];
        if(versions.count<=10000) for(id item in versions) {
            if(![item isKindOfClass:NSDictionary.class]) continue;
            NSString *identifier=item[@"id"], *name=item[@"version_number"];
            if(![identifier isKindOfClass:NSString.class] || ![name isKindOfClass:NSString.class] || identifier.length==0 || identifier.length>64 || name.length==0 || name.length>120 || [identifier rangeOfCharacterFromSet:invalid].location!=NSNotFound) continue;
            NSArray *games=[item[@"game_versions"] isKindOfClass:NSArray.class] ? item[@"game_versions"] : @[];
            NSArray *loaders=[item[@"loaders"] isKindOfClass:NSArray.class] ? item[@"loaders"] : @[];
            BOOL compatible=[games containsObject:@"26.3"] && (![row[@"type"] isEqualToString:@"mod"] || [loaders containsObject:@"fabric"]);
            [valid addObject:@{@"id":identifier,@"name":name,@"compatible":@(compatible)}];
        }
        dispatch_async(dispatch_get_main_queue(), ^{
            HRZCatalogController *view=weakSelf; if(!view || view.generation!=request) return; view.task=nil;
            if(!versions || versions.count>10000 || valid.count==0) {view.status.text=hrz_tr(@"Không tải được danh sách phiên bản hoặc danh sách quá lớn.", @"Could not load versions, or the list is too large."); return;}
            view.status.text=hrz_tr(@"Chọn phiên bản", @"Select a version");
            [view showVersions:valid row:row page:0];
        });
    }];
    [self.task resume];
}
// Present manageable pages without dropping older versions from the API response.
// The response itself remains bounded and may omit versions if Modrinth changes its API.
- (void)showVersions:(NSArray<NSDictionary *> *)versions row:(NSDictionary *)row page:(NSUInteger)page {
    const NSUInteger pageSize=20;
    if(self.installing || page >= (versions.count + pageSize - 1)/pageSize) return;
    NSUInteger first=page*pageSize, end=MIN(first+pageSize,versions.count);
    NSString *message=[NSString stringWithFormat:hrz_tr(@"Phiên bản %lu–%lu / %lu. Chưa hỗ trợ dependency.", @"Versions %lu–%lu of %lu. Dependencies are not supported."), (unsigned long)(first+1),(unsigned long)end,(unsigned long)versions.count];
    UIAlertController *chooser=[UIAlertController alertControllerWithTitle:row[@"title"] message:message preferredStyle:UIAlertControllerStyleActionSheet];
    [chooser addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Hủy", @"Cancel") style:UIAlertActionStyleCancel handler:nil]];
    __weak HRZCatalogController *weakSelf=self;
    if(page>0) [chooser addAction:[UIAlertAction actionWithTitle:hrz_tr(@"← Trang trước", @"← Previous page") style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){(void)a; [weakSelf showVersions:versions row:row page:page-1];}]];
    if(end<versions.count) [chooser addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Trang tiếp →", @"Next page →") style:UIAlertActionStyleDefault handler:^(UIAlertAction *a){(void)a; [weakSelf showVersions:versions row:row page:page+1];}]];
    for(NSUInteger i=first; i<end; i++) {
        NSDictionary *v=versions[i];
        BOOL mod=[row[@"type"] isEqualToString:@"mod"];
        NSString *match=[v[@"compatible"] boolValue] ? (mod ? @"26.3/Fabric" : @"26.3") : (mod ? hrz_tr(@"khác phiên bản hoặc loader", @"other version or loader") : hrz_tr(@"khác phiên bản", @"other game version"));
        NSString *label=[NSString stringWithFormat:@"%@ · %@",v[@"name"],match];
        [chooser addAction:[UIAlertAction actionWithTitle:label style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) {
            (void)a; HRZCatalogController *current=weakSelf; if(!current) return;
            NSString *warning;
            if (mod) warning=[v[@"compatible"] boolValue] ? hrz_tr(@"Có khai báo 26.3/Fabric nhưng vẫn chưa đảm bảo tương thích Horizon.", @"Lists 26.3/Fabric, but Horizon compatibility is not guaranteed.") : hrz_tr(@"Không khai báo hỗ trợ 26.3/Fabric. File có thể không chạy hoặc làm game lỗi.", @"Does not list 26.3/Fabric. It may not run or may crash the game.");
            else warning=[v[@"compatible"] boolValue] ? hrz_tr(@"Có khai báo 26.3 nhưng vẫn chưa đảm bảo tương thích Horizon.", @"Lists 26.3, but Horizon compatibility is not guaranteed.") : hrz_tr(@"Không khai báo hỗ trợ 26.3. Gói có thể không chạy hoặc làm game lỗi.", @"Does not list 26.3. The pack may not work or may crash the game.");
            UIAlertController *confirm=[UIAlertController alertControllerWithTitle:hrz_tr(@"Cài phiên bản này?", @"Install this version?") message:warning preferredStyle:UIAlertControllerStyleAlert];
            [confirm addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Hủy", @"Cancel") style:UIAlertActionStyleCancel handler:nil]];
            [confirm addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Cài thử", @"Install (experimental)") style:UIAlertActionStyleDefault handler:^(UIAlertAction *b){(void)b; [weakSelf installRow:row version:v[@"id"]];}]];
            [current presentViewController:confirm animated:YES completion:nil];
        }]];
    }
    if(chooser.popoverPresentationController) {chooser.popoverPresentationController.sourceView=self.view; chooser.popoverPresentationController.sourceRect=CGRectMake(CGRectGetMidX(self.view.bounds),CGRectGetMidY(self.view.bounds),1,1);}
    [self presentViewController:chooser animated:YES completion:nil];
}
- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES]; NSDictionary *row=self.results[indexPath.row];
    [self chooseVersionFor:row];
}
@end

@interface HRZLobbyView : UIView <UIDocumentPickerDelegate>
@property(nonatomic, strong) CAGradientLayer *rainbow;
@property(nonatomic, strong) UIButton *accountButton;
@property(nonatomic, strong) NSTimer *accountTimer;
@property(nonatomic, copy) NSString *shownAccountCode;
@property(nonatomic, copy) NSString *skinAccountSignature;
@property(nonatomic, copy) NSString *skinPreviewSource;
@property(nonatomic) BOOL skinPreviewPending;
@property(nonatomic, strong) UIImage *localSkinImage;
@property(nonatomic, strong) UIImage *localCapeImage;
@property(nonatomic) BOOL localSkinSlim;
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
@property(nonatomic, strong) UIDocumentPickerViewController *packPicker;
@property(nonatomic, copy) NSString *packKind;
@property(nonatomic) BOOL importingPack;
- (void)applyAppearance;
- (void)refreshAccount;
- (void)refreshSkinFace;
- (UIView *)skinPreview;
- (void)openAccount:(UIButton *)sender;
- (void)showElyLogin;
- (void)showSavedAccounts;
- (void)confirmAccountSignout;
- (void)showAccountCode:(NSDictionary *)data force:(BOOL)force;
- (void)changeTheme:(UISegmentedControl *)sender;
- (void)changeOpacity:(UISlider *)sender;
- (void)changePlayColor:(UISegmentedControl *)sender;
- (void)changePlayOpacity:(UISlider *)sender;
- (void)selectTab:(UIButton *)sender;
- (void)playGame:(UIButton *)sender;
- (void)reloadContent;
- (void)openCatalog:(UIButton *)sender;
- (void)choosePack:(UIButton *)sender;
- (void)importPackURL:(NSURL *)source kind:(NSString *)kind;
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

static UIImage *hrz_rgba_image(NSArray *rgba) {
    if (![rgba isKindOfClass:NSArray.class] || rgba.count != 64*64*4) return nil;
    NSMutableData *raw=[NSMutableData dataWithLength:64*64*4]; uint8_t *bytes=raw.mutableBytes;
    for (NSUInteger i=0; i<rgba.count; i++) { id n=rgba[i]; if (![n isKindOfClass:NSNumber.class] || [n integerValue]<0 || [n integerValue]>255) return nil; bytes[i]=[n unsignedCharValue]; }
    CGColorSpaceRef colors=CGColorSpaceCreateDeviceRGB(); CGDataProviderRef provider=CGDataProviderCreateWithCFData((__bridge CFDataRef)raw); UIImage *image=nil;
    if (colors && provider) { CGImageRef cg=CGImageCreate(64,64,8,32,64*4,colors,kCGImageAlphaLast|kCGBitmapByteOrder32Big,provider,NULL,false,kCGRenderingIntentDefault); if (cg) { image=[UIImage imageWithCGImage:cg scale:1 orientation:UIImageOrientationUp]; CGImageRelease(cg); } }
    if (provider) CGDataProviderRelease(provider); if (colors) CGColorSpaceRelease(colors); return image;
}
// SceneKit uses six independently cropped atlas faces per cuboid. The preview is
// deliberately limited to the local skin and never guesses an account cape.
static UIImage *hrz_skin_crop(UIImage *skin, CGRect rect) {
    CGImageRef piece=CGImageCreateWithImageInRect(skin.CGImage,rect); if (!piece) return nil;
    UIImage *image=[UIImage imageWithCGImage:piece scale:1 orientation:UIImageOrientationUp]; CGImageRelease(piece); return image;
}
static SCNNode *hrz_skin_box(UIImage *skin, CGFloat w, CGFloat h, CGFloat d, NSArray<NSValue *> *rects, SCNVector3 position) {
    SCNBox *box=[SCNBox boxWithWidth:w height:h length:d chamferRadius:0]; NSMutableArray<SCNMaterial *> *materials=[NSMutableArray array];
    for (NSValue *value in rects) {
        SCNMaterial *material=[SCNMaterial material]; material.diffuse.contents=hrz_skin_crop(skin,value.CGRectValue) ?: UIColor.clearColor;
        material.diffuse.magnificationFilter=SCNFilterModeNearest; material.diffuse.minificationFilter=SCNFilterModeNearest;
        material.lightingModelName=SCNLightingModelConstant; material.doubleSided=YES; [materials addObject:material];
    }
    box.materials=materials; SCNNode *node=[SCNNode nodeWithGeometry:box]; node.position=position; return node;
}
#define HRZ_RECT(x,y,w,h) [NSValue valueWithCGRect:CGRectMake(x,y,w,h)]

@implementation HRZLobbyView
- (instancetype)initWithFrame:(CGRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    self.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    self.backgroundColor = rgb(.07,.055,.105);
    _rainbow = [CAGradientLayer layer]; _rainbow.colors = @[(id)rgb(.8,.16,.35).CGColor,(id)rgb(.95,.65,.15).CGColor,(id)rgb(.2,.7,.5).CGColor,(id)rgb(.2,.38,.8).CGColor,(id)rgb(.6,.25,.72).CGColor]; _rainbow.startPoint = CGPointMake(0,0); _rainbow.endPoint = CGPointMake(1,1); _rainbow.hidden = YES; [self.layer insertSublayer:_rainbow atIndex:0];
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
    _cardTitle = text(@"hrzbikini", 21, UIFontWeightBold, UIColor.whiteColor); [_card addSubview:_cardTitle];
    _cardDetail = text(hrz_tr(@"Sẵn sàng khám phá thế giới của bạn.", @"Ready to explore your world."), 12, UIFontWeightRegular, rgb(.72,.69,.78)); _cardDetail.numberOfLines = 0; [_card addSubview:_cardDetail];
    _play = action(@"▶   Play"); _play.backgroundColor = rgb(.52,.36,.82); [_play addTarget:self action:@selector(playGame:) forControlEvents:UIControlEventTouchUpInside]; [_card addSubview:_play];
    _accountButton = action(hrz_tr(@"Tài khoản", @"Account"));
    UIImage *accountIcon = [UIImage systemImageNamed:@"person.crop.circle"];
    if (accountIcon) { [_accountButton setImage:accountIcon forState:UIControlStateNormal]; _accountButton.imageEdgeInsets = UIEdgeInsetsMake(0,0,0,6); }
    [_accountButton addTarget:self action:@selector(openAccount:) forControlEvents:UIControlEventTouchUpInside]; [self addSubview:_accountButton];
    _contentList = [UIScrollView new]; _contentList.hidden = YES; _contentList.alwaysBounceVertical = YES; [self addSubview:_contentList];
    _rows = [NSMutableArray array];
    _listMessage = text(@"", 12, UIFontWeightRegular, rgb(.72,.69,.78)); _listMessage.numberOfLines = 0; [_contentList addSubview:_listMessage];
    NSArray *titles = hrz_vietnamese() ? @[@"Chơi", @"Mods", @"Tài nguyên", @"Shaders", @"Đã cài", @"Cài đặt", @"Skins"] : @[@"Play", @"Mods", @"Resource Pack", @"Shaders", @"Installed", @"Settings", @"Skins"];
    NSArray *symbols = @[@"play.fill", @"square.stack.3d.up", @"square.stack", @"sparkles", @"tray.full", @"gearshape", @"person.crop.square"];
    NSMutableArray *tabs = [NSMutableArray array];
    for (NSInteger i=0; i<(NSInteger)titles.count; ++i) {
        UIButton *tab = action(titles[i]); tab.tag = i; tab.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
        tab.contentEdgeInsets = UIEdgeInsetsMake(0,10,0,4); tab.titleLabel.font = [UIFont systemFontOfSize:12 weight:UIFontWeightSemibold];
        UIImage *symbol = [UIImage systemImageNamed:symbols[i]];
        UIVisualEffectView *glass = [[UIVisualEffectView alloc] initWithEffect:[UIBlurEffect effectWithStyle:UIBlurEffectStyleSystemThinMaterial]];
        glass.frame = tab.bounds; glass.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight; glass.userInteractionEnabled = NO; glass.tag = 991; glass.alpha = .35; glass.layer.cornerRadius = 11; glass.clipsToBounds = YES; [tab insertSubview:glass atIndex:0];
        if (symbol) { [tab setImage:symbol forState:UIControlStateNormal]; tab.tintColor = rgb(.75,.67,.88); tab.imageEdgeInsets = UIEdgeInsetsMake(0,0,0,6); tab.titleEdgeInsets = UIEdgeInsetsMake(0,5,0,0); }
        [tab addTarget:self action:@selector(selectTab:) forControlEvents:UIControlEventTouchUpInside]; [self addSubview:tab]; [tabs addObject:tab];
    }
    _tabs = tabs;
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(pauseVideo:) name:UIApplicationDidEnterBackgroundNotification object:nil];
    [[NSNotificationCenter defaultCenter] addObserver:self selector:@selector(resumeVideo:) name:UIApplicationDidBecomeActiveNotification object:nil];
    [self selectTab:tabs[0]]; [self loadVideo]; [self applyAppearance]; [self refreshAccount];
    __weak HRZLobbyView *weakSelf = self;
    _accountTimer = [NSTimer scheduledTimerWithTimeInterval:1.0 repeats:YES block:^(NSTimer *timer) { (void)timer; [weakSelf refreshAccount]; }];
    return self;
}
- (void)selectTab:(UIButton *)sender {
    NSInteger n = sender.tag; if (n < 0 || n >= (NSInteger)self.tabs.count) return;
    NSArray *titles = hrz_vietnamese() ? @[@"Chơi", @"Mods", @"Tài nguyên", @"Shaders", @"Đã cài", @"Cài đặt", @"Skins"] : @[@"Play", @"Mods", @"Resource Pack", @"Shaders", @"Installed", @"Settings", @"Skins"];
    NSArray *descriptions = hrz_vietnamese() ? @[@"Chào mừng trở lại", @"Danh mục mod", @"Gói tài nguyên", @"Đồ họa", @"Nội dung đã cài", @"Tùy chỉnh", @"Ngoại hình"] : @[@"Welcome back", @"Mod catalog", @"Resource packs", @"Graphics", @"Installed content", @"Customize", @"Appearance"];
    self.selected = n; self.heading.text = titles[n]; self.detail.text = descriptions[n];
    self.cardTitle.text = n == 0 ? @"hrzbikini" : titles[n];
    self.cardDetail.text = n == 0 ? hrz_tr(@"Sẵn sàng khám phá thế giới của bạn.", @"Ready to explore your world.") : hrz_tr(@"Trang này chưa được tích hợp. Hãy quản lý trong game sau khi nhấn Play.", @"Manage this content in game after pressing Play.");
    self.play.hidden = n != 0;
    BOOL listPage = n >= 1 && n <= 6;
    self.card.hidden = listPage; self.contentList.hidden = !listPage;
    if (listPage) [self reloadContent];
    if (!UIAccessibilityIsReduceMotionEnabled()) {
        UIView *content = listPage ? self.contentList : self.card;
        content.alpha = 0.0; content.transform = CGAffineTransformMakeTranslation(0, 8);
        [UIView animateWithDuration:0.25 delay:0 options:UIViewAnimationOptionBeginFromCurrentState|UIViewAnimationOptionAllowUserInteraction animations:^{ content.alpha=1.0; content.transform=CGAffineTransformIdentity; } completion:nil];
    }
    [self applyAppearance];
    if (!UIAccessibilityIsReduceMotionEnabled()) {
        sender.transform = CGAffineTransformMakeScale(.96, .96);
        [UIView animateWithDuration:.18 animations:^{ sender.transform = CGAffineTransformIdentity; }];
    }
    [self setNeedsLayout];
}
- (void)playGame:(UIButton *)sender {
    (void)sender;
    NSDictionary *reply = content_reply(hrz_account_status());
    NSDictionary *data = [reply[@"data"] isKindOfClass:NSDictionary.class] ? reply[@"data"] : nil;
    if (!data || [data[@"busy"] boolValue]) {
        UIViewController *presenter = self.window.rootViewController;
        while (presenter.presentedViewController) presenter = presenter.presentedViewController;
        if (presenter) {
            UIAlertController *alert = [UIAlertController alertControllerWithTitle:hrz_tr(@"Tài khoản", @"Account") message:hrz_tr(@"Hãy đợi đăng nhập hoàn tất hoặc hủy trước khi nhấn Play.", @"Wait for sign-in to finish or cancel it before pressing Play.") preferredStyle:UIAlertControllerStyleAlert];
            [alert addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Đóng", @"Close") style:UIAlertActionStyleCancel handler:nil]];
            [presenter presentViewController:alert animated:YES completion:nil];
        }
        return;
    }
    atomic_store(&hrz_play, true);
}
- (void)reloadContent {
    for (UIView *row in self.rows) [row removeFromSuperview]; [self.rows removeAllObjects];
    NSArray *kinds = @[@"", @"mods", @"packs", @"shaders", @"installed", @"settings", @"skins"];
    NSString *kind = kinds[self.selected];
    NSDictionary *result = content_reply(hrz_content_list(kind.UTF8String));
    BOOL loaded = [result[@"ok"] boolValue];
    if (!loaded && self.selected != 5 && self.selected != 1) { self.listMessage.text = result[@"error"] ?: @"Không tải được danh sách"; [self setNeedsLayout]; return; }
    NSArray *items = loaded && [result[@"data"] isKindOfClass:NSArray.class] ? result[@"data"] : @[];
    NSArray *emptyMessages = @[@"", hrz_tr(@"Không có mod tích hợp trong app.", @"No built-in mods."), hrz_tr(@"Chưa có pack. Thêm vào resourcepacks bằng Files.", @"No resource packs. Add them to resourcepacks with Files."), hrz_tr(@"Chưa có shader. Thêm vào shaderpacks bằng Files.", @"No shaders. Add them to shaderpacks with Files."), hrz_tr(@"Chưa có nội dung cài đặt.", @"No installed content."), hrz_tr(@"Không có cài đặt.", @"No settings available."), hrz_tr(@"Chưa có skin PNG. Thêm vào skins bằng Files.", @"No PNG skins. Add them to skins with Files.")];
    self.listMessage.text = items.count ? (self.selected == 6 ? hrz_tr(@"Skin chỉ thay trong game; không tự tải lên tài khoản.", @"Skins change only in game and are not uploaded to your account.") : hrz_tr(@"Đã cài trong máy. Thay đổi có hiệu lực khi nhấn Play.", @"Installed on this device. Changes apply when you press Play.")) : emptyMessages[self.selected];
    if (!loaded) self.listMessage.text = result[@"error"] ?: hrz_tr(@"Không tải được cài đặt game.", @"Could not load game settings.");
    if (loaded && self.selected == 6) {
        if ([self.skinPreviewSource isEqualToString:@"account_pending"]) self.listMessage.text = hrz_tr(@"Đang tải skin tài khoản Microsoft…", @"Loading Microsoft account skin…");
        else if ([self.skinPreviewSource isEqualToString:@"account_failed"]) self.listMessage.text = hrz_tr(@"Không tải được skin tài khoản. Có thể chọn skin PNG trên máy.", @"Could not load account skin. You can select a local PNG skin.");
        else if ([self.skinPreviewSource isEqualToString:@"microsoft"]) self.listMessage.text = hrz_tr(@"Skin tài khoản Microsoft · chọn PNG để thay riêng trong game.", @"Microsoft account skin · select a PNG for an in-game override.");
        else if ([self.skinPreviewSource isEqualToString:@"unavailable"]) self.listMessage.text = hrz_tr(@"Chưa có skin tài khoản để xem; có thể chọn PNG trên máy.", @"No account skin preview available; you can select a local PNG.");
    }
    if (self.selected == 6 && self.localSkinImage) {
        UIView *preview=[self skinPreview];
        if (preview) { preview.tag=104; [self.contentList addSubview:preview]; [self.rows addObject:preview]; }
    }
    if (self.selected == 2 || self.selected == 3) {
        for (NSArray *entry in @[@[hrz_tr(@"⌕  Duyệt Modrinth trong sảnh", @"⌕  Browse Modrinth"), NSStringFromSelector(@selector(openCatalog:))], @[hrz_tr(@"＋  Nhập file ZIP từ Tệp", @"＋  Import ZIP from Files"), NSStringFromSelector(@selector(choosePack:))]]) {
            UIButton *row = action(entry[0]); row.tag = 103; row.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
            row.contentEdgeInsets = UIEdgeInsetsMake(0,12,0,4); [row addTarget:self action:NSSelectorFromString(entry[1]) forControlEvents:UIControlEventTouchUpInside];
            [self.contentList addSubview:row]; [self.rows addObject:row];
        }
        self.listMessage.text = self.selected == 3 ? hrz_tr(@"Shader cần tương thích renderer Horizon; không đảm bảo mọi shader Java chạy.", @"Shaders must support the Horizon renderer; Java shader compatibility is not guaranteed.") : hrz_tr(@"Chọn ZIP tương thích; sau khi nhập hãy bật gói trong danh sách.", @"Choose a compatible ZIP, then enable the pack in the list.");
    }
    if (self.selected == 1) {
        UIButton *browser = action(hrz_tr(@"⌕  Tìm mod Modrinth", @"⌕  Browse Modrinth mods"));
        browser.tag=103; browser.contentHorizontalAlignment=UIControlContentHorizontalAlignmentLeft;
        browser.contentEdgeInsets=UIEdgeInsetsMake(0,12,0,4);
        [browser addTarget:self action:@selector(openCatalog:) forControlEvents:UIControlEventTouchUpInside];
        [self.contentList addSubview:browser]; [self.rows addObject:browser];
        UIButton *import = action(hrz_tr(@"＋  Thêm JAR từ Tệp (chưa chạy được)", @"＋  Import JAR from Files (experimental)"));
        import.tag = 103; import.backgroundColor = rgb(.19,.14,.27);
        import.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
        import.contentEdgeInsets = UIEdgeInsetsMake(0,12,0,4);
        [import addTarget:self action:@selector(chooseJar:) forControlEvents:UIControlEventTouchUpInside];
        [self.contentList addSubview:import]; [self.rows addObject:import];
        self.listMessage.text = loaded ? hrz_tr(@"Fabric thử nghiệm: cài JAR không đảm bảo mod chạy. Hãy bật Fabric và khởi động lại.", @"Experimental Fabric: installing a JAR does not guarantee it runs. Enable Fabric and restart.") : hrz_tr(@"Không tải được danh sách mod HRZ.", @"Could not load the HRZ mod list.");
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
    if (self.selected == 1) {
        NSDictionary *java = content_reply(hrz_content_list("java-mods"));
        NSArray *javaItems = [java[@"data"] isKindOfClass:NSArray.class] ? java[@"data"] : @[];
        if ([java[@"ok"] boolValue] && javaItems.count) {
            self.listMessage.text = @"JAR trong mods-java: bật/tắt file không đảm bảo mod chạy; khởi động lại sau khi thay đổi.";
            for (NSDictionary *item in javaItems) {
                if (![item isKindOfClass:NSDictionary.class] || ![item[@"id"] isKindOfClass:NSString.class]) continue;
                if ([item[@"kind"] isEqualToString:@"java-warning"]) {
                    UILabel *warning = text(item[@"id"], 13, UIFontWeightRegular, UIColor.whiteColor);
                    warning.tag=103; [self.contentList addSubview:warning]; [self.rows addObject:warning]; continue;
                }
                BOOL conflict=[item[@"conflict"] boolValue];
                UIView *row=[UIView new]; row.backgroundColor=rgb(.115,.09,.16); row.layer.cornerRadius=12;
                NSString *label=item[@"label"];
                NSString *shown=[label isKindOfClass:NSString.class] && label.length ? label : item[@"id"];
                NSString *suffix;
                if (conflict) suffix=@"trùng file, cần kiểm tra";
                else if ([item[@"loaded"] boolValue]) suffix=@"đã nạp ở lần chạy trước";
                else if ([item[@"reason"] isKindOfClass:NSString.class] && [item[@"reason"] length]) suffix=[NSString stringWithFormat:@"lỗi: %@", item[@"reason"]];
                else suffix=@"chưa xác nhận";
                if ([item[@"heavy"] boolValue]) suffix=[suffix stringByAppendingString:@" · nặng"];
                NSString *title=[NSString stringWithFormat:@"%@ · %@",shown,suffix];
                UILabel *titleLabel=text(title,13,UIFontWeightSemibold,UIColor.whiteColor); titleLabel.tag=101; titleLabel.lineBreakMode=NSLineBreakByTruncatingMiddle; [row addSubview:titleLabel];
                HRZSwitch *sw=[HRZSwitch new]; sw.identifier=item[@"id"]; sw.kind=@"java-mods"; sw.on=[item[@"enabled"] boolValue]; sw.enabled=!conflict; sw.tag=102;
                [sw addTarget:self action:@selector(changeSwitch:) forControlEvents:UIControlEventValueChanged]; [row addSubview:sw]; [self.contentList addSubview:row]; [self.rows addObject:row];
            }
        }
    }
    if (self.selected == 5) {
        NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
        UIView *languageRow=[UIView new]; languageRow.layer.cornerRadius=12;
        UILabel *languageLabel=text(@"English / Tiếng Việt",13,UIFontWeightSemibold,UIColor.whiteColor); languageLabel.tag=101; [languageRow addSubview:languageLabel];
        HRZSwitch *language=[HRZSwitch new]; language.identifier=@"vietnamese"; language.kind=@"language"; language.on=hrz_vietnamese(); language.tag=102;
        [language addTarget:self action:@selector(changeSwitch:) forControlEvents:UIControlEventValueChanged]; [languageRow addSubview:language]; [self.contentList addSubview:languageRow]; [self.rows addObject:languageRow];
        NSInteger theme = [defaults integerForKey:@"hrz.lobby.theme"];
        if (theme < 0 || theme > 4) theme = 0;
        UISegmentedControl *themes = [[UISegmentedControl alloc] initWithItems:hrz_vietnamese() ? @[@"Đen", @"Xanh", @"Vàng", @"Trắng", @"🌈"] : @[@"Black", @"Blue", @"Gold", @"White", @"🌈"]];
        themes.selectedSegmentIndex = theme; themes.tag = 103;
        [themes addTarget:self action:@selector(changeTheme:) forControlEvents:UIControlEventValueChanged];
        [self.contentList addSubview:themes]; [self.rows addObject:themes];
        UIView *opacityRow = [UIView new]; opacityRow.tag = 103; opacityRow.layer.cornerRadius = 12;
        UILabel *opacityLabel = text(hrz_tr(@"Độ đậm sảnh", @"Lobby opacity"), 13, UIFontWeightSemibold, UIColor.whiteColor);
        UISlider *opacity = [UISlider new]; opacity.minimumValue = .2; opacity.maximumValue = .95;
        opacity.value = [defaults objectForKey:@"hrz.lobby.opacity"] ? [defaults floatForKey:@"hrz.lobby.opacity"] : .75;
        [opacity addTarget:self action:@selector(changeOpacity:) forControlEvents:UIControlEventValueChanged];
        UIStackView *stack = [[UIStackView alloc] initWithArrangedSubviews:@[opacityLabel, opacity]]; stack.axis = UILayoutConstraintAxisHorizontal; stack.spacing = 12; stack.alignment = UIStackViewAlignmentCenter; stack.translatesAutoresizingMaskIntoConstraints = NO;
        [opacityRow addSubview:stack]; [NSLayoutConstraint activateConstraints:@[[stack.leadingAnchor constraintEqualToAnchor:opacityRow.leadingAnchor constant:12], [stack.trailingAnchor constraintEqualToAnchor:opacityRow.trailingAnchor constant:-12], [stack.topAnchor constraintEqualToAnchor:opacityRow.topAnchor], [stack.bottomAnchor constraintEqualToAnchor:opacityRow.bottomAnchor]]];
        [self.contentList addSubview:opacityRow]; [self.rows addObject:opacityRow];
        // One shared button accent; Play retains its independent opacity.
        UILabel *playColorLabel = text(hrz_tr(@"Màu tất cả nút", @"Button colors"), 13, UIFontWeightSemibold, UIColor.whiteColor);
        playColorLabel.tag = 103; [self.contentList addSubview:playColorLabel]; [self.rows addObject:playColorLabel];
        UISegmentedControl *playColors = [[UISegmentedControl alloc] initWithItems:hrz_vietnamese() ? @[@"Theme", @"Đỏ", @"Xanh", @"Lục", @"Vàng", @"Tím", @"Đen"] : @[@"Theme", @"Red", @"Blue", @"Green", @"Gold", @"Purple", @"Black"]];
        NSInteger playIndex = [defaults integerForKey:@"hrz.lobby.playColor"];
        playColors.selectedSegmentIndex = (playIndex >= 0 && playIndex <= 6) ? playIndex : 0;
        playColors.tag = 103; [playColors addTarget:self action:@selector(changePlayColor:) forControlEvents:UIControlEventValueChanged];
        [self.contentList addSubview:playColors]; [self.rows addObject:playColors];
        UIView *playAlphaRow = [UIView new]; playAlphaRow.tag = 103; playAlphaRow.layer.cornerRadius = 12;
        UILabel *playAlphaLabel = text(hrz_tr(@"Độ đậm nút Play", @"Play button opacity"), 13, UIFontWeightSemibold, UIColor.whiteColor);
        UISlider *playAlpha = [UISlider new]; playAlpha.minimumValue = .2; playAlpha.maximumValue = 1.0;
        playAlpha.value = [defaults objectForKey:@"hrz.lobby.playOpacity"] ? [defaults floatForKey:@"hrz.lobby.playOpacity"] : 1.0;
        [playAlpha addTarget:self action:@selector(changePlayOpacity:) forControlEvents:UIControlEventValueChanged];
        UIStackView *playStack = [[UIStackView alloc] initWithArrangedSubviews:@[playAlphaLabel, playAlpha]];
        playStack.axis = UILayoutConstraintAxisHorizontal; playStack.spacing = 12; playStack.alignment = UIStackViewAlignmentCenter; playStack.translatesAutoresizingMaskIntoConstraints = NO;
        [playAlphaRow addSubview:playStack]; [NSLayoutConstraint activateConstraints:@[[playStack.leadingAnchor constraintEqualToAnchor:playAlphaRow.leadingAnchor constant:12], [playStack.trailingAnchor constraintEqualToAnchor:playAlphaRow.trailingAnchor constant:-12], [playStack.topAnchor constraintEqualToAnchor:playAlphaRow.topAnchor], [playStack.bottomAnchor constraintEqualToAnchor:playAlphaRow.bottomAnchor]]];
        [self.contentList addSubview:playAlphaRow]; [self.rows addObject:playAlphaRow];
        UIView *soundRow = [UIView new]; soundRow.layer.cornerRadius = 12;
        UILabel *soundLabel = text(hrz_tr(@"Âm thanh nút sảnh", @"Lobby button sounds"), 13, UIFontWeightSemibold, UIColor.whiteColor); soundLabel.tag = 101; [soundRow addSubview:soundLabel];
        HRZSwitch *clicks = [HRZSwitch new]; clicks.identifier = @"clicks"; clicks.kind = @"lobby"; clicks.on = ![defaults boolForKey:@"hrz.lobby.muteClicks"]; clicks.tag = 102;
        [clicks addTarget:self action:@selector(changeSwitch:) forControlEvents:UIControlEventValueChanged]; [soundRow addSubview:clicks]; [self.contentList addSubview:soundRow]; [self.rows addObject:soundRow];
        for (NSArray *entry in @[@[hrz_tr(@"Chọn video nền", @"Choose background video"), NSStringFromSelector(@selector(chooseVideo:))], @[hrz_tr(@"Xóa video nền", @"Remove background video"), NSStringFromSelector(@selector(removeVideo:))]]) {
            UIButton *row = action(entry[0]); row.tag = 103; row.backgroundColor = rgb(.19,.14,.27); row.contentHorizontalAlignment = UIControlContentHorizontalAlignmentLeft;
            row.contentEdgeInsets = UIEdgeInsetsMake(0,12,0,4); [row addTarget:self action:NSSelectorFromString(entry[1]) forControlEvents:UIControlEventTouchUpInside];
            [self.contentList addSubview:row]; [self.rows addObject:row];
        }
        UIView *row = [UIView new]; row.backgroundColor = rgb(.115,.09,.16); row.layer.cornerRadius = 12;
        UILabel *name = text(hrz_tr(@"Âm thanh video", @"Video sound"), 13, UIFontWeightSemibold, UIColor.whiteColor); name.tag = 101; [row addSubview:name];
        HRZSwitch *sw = [HRZSwitch new]; sw.identifier = @"sound"; sw.kind = @"video"; sw.onTintColor = rgb(.52,.36,.82); sw.on = [[NSUserDefaults standardUserDefaults] boolForKey:@"hrz.lobby.videoSound"]; sw.tag = 102;
        [sw addTarget:self action:@selector(changeSwitch:) forControlEvents:UIControlEventValueChanged]; [row addSubview:sw]; [self.contentList addSubview:row]; [self.rows addObject:row];
    }
    for (NSDictionary *item in items) {
        if (![item isKindOfClass:NSDictionary.class] || ![item[@"id"] isKindOfClass:NSString.class]) continue;
        UIView *row = [UIView new]; row.backgroundColor = rgb(.115,.09,.16); row.layer.cornerRadius = 12;
        NSString *itemKind = [item[@"kind"] isKindOfClass:NSString.class] ? item[@"kind"] : kind;
        NSString *display = self.selected == 4 ? [NSString stringWithFormat:@"%@  ·  %@", itemKind.uppercaseString, item[@"id"]] : (self.selected == 5 ? hrz_setting_title(item[@"id"]) : item[@"id"]);
        UILabel *name = text(display, 13, UIFontWeightSemibold, UIColor.whiteColor); name.tag = 101; name.numberOfLines = self.selected == 5 ? 2 : 1; name.lineBreakMode = self.selected == 5 ? NSLineBreakByWordWrapping : NSLineBreakByTruncatingMiddle; [row addSubview:name];
        HRZSwitch *sw = [HRZSwitch new]; sw.identifier = item[@"id"]; sw.kind = itemKind; sw.onTintColor = rgb(.52,.36,.82); sw.on = [item[@"enabled"] boolValue]; sw.tag = 102;
        [sw addTarget:self action:@selector(changeSwitch:) forControlEvents:UIControlEventValueChanged]; [row addSubview:sw]; [self.contentList addSubview:row]; [self.rows addObject:row];
    }
    [self applyAppearance]; [self setNeedsLayout];
}
- (void)changeSwitch:(HRZSwitch *)sender {
    if ([sender.kind isEqualToString:@"language"]) {
        [NSUserDefaults.standardUserDefaults setBool:sender.on forKey:@"hrz.lobby.vietnamese"];
        NSArray *titles=hrz_vietnamese() ? @[@"Chơi",@"Mods",@"Tài nguyên",@"Shaders",@"Đã cài",@"Cài đặt",@"Skins"] : @[@"Play",@"Mods",@"Resource Pack",@"Shaders",@"Installed",@"Settings",@"Skins"];
        for (NSInteger i=0;i<(NSInteger)self.tabs.count && i<(NSInteger)titles.count;i++) [self.tabs[i] setTitle:titles[i] forState:UIControlStateNormal];
        [self selectTab:self.tabs[self.selected]];
        [self refreshAccount];
        self.listMessage.text=hrz_tr(@"Đã chọn Tiếng Việt.",@"English selected.");
        return;
    }
    if ([sender.kind isEqualToString:@"lobby"]) {
        [[NSUserDefaults standardUserDefaults] setBool:!sender.on forKey:@"hrz.lobby.muteClicks"];
        if (sender.on) AudioServicesPlaySystemSound(1104);
        self.listMessage.text = sender.on ? hrz_tr(@"Đã bật âm thanh nút hệ thống.", @"System button sounds enabled.") : hrz_tr(@"Đã tắt âm thanh nút sảnh.", @"Lobby button sounds disabled.");
        return;
    }
    if ([sender.kind isEqualToString:@"video"]) {
        [[NSUserDefaults standardUserDefaults] setBool:sender.on forKey:@"hrz.lobby.videoSound"];
        self.videoPlayer.muted = !sender.on;
        self.listMessage.text = sender.on ? hrz_tr(@"Video nền: đã bật âm thanh.", @"Background video sound enabled.") : hrz_tr(@"Video nền: đã tắt âm thanh.", @"Background video sound disabled.");
        return;
    }
    NSDictionary *result = content_reply(hrz_content_toggle(sender.kind.UTF8String, sender.identifier.UTF8String, sender.on));
    if (![result[@"ok"] boolValue]) { sender.on = !sender.on; self.listMessage.text = result[@"error"] ?: hrz_tr(@"Không lưu được thay đổi", @"Could not save changes"); }
    else if ([sender.kind isEqualToString:@"java-mods"]) { [self reloadContent]; self.listMessage.text = hrz_tr(@"Đã đổi trạng thái file JAR; mod chưa được nạp. Khởi động lại sau khi thay đổi.", @"JAR state changed; the mod has not been loaded. Restart after changes."); }
    else if ([sender.kind isEqualToString:@"shaders"] || [sender.kind isEqualToString:@"skins"]) { if ([sender.kind isEqualToString:@"skins"]) [self refreshSkinFace]; [self reloadContent]; self.listMessage.text = hrz_tr(@"Đã lưu. Thay đổi có hiệu lực khi nhấn Play.", @"Saved. Changes apply when you press Play."); }
    else if ([sender.kind isEqualToString:@"settings"] && [sender.identifier isEqualToString:@"Fabric Java (thử nghiệm, có thể lỗi)"]) { self.listMessage.text = sender.on ? hrz_tr(@"Chỉ để thử: Fabric có thể lỗi, crash hoặc hết bộ nhớ; mod chưa kết nối đầy đủ với game. Chỉ dùng JAR tin cậy.", @"Experimental: Fabric may crash or run out of memory; mod integration is incomplete. Use trusted JARs only.") : hrz_tr(@"Đã tắt thử nghiệm Fabric cho lần mở game tiếp theo; nếu JVM đã chạy, hãy đóng hẳn app.", @"Experimental Fabric is disabled for the next launch. If the JVM has already started, fully close the app."); }
    else if ([sender.kind isEqualToString:@"settings"] && [sender.identifier isEqualToString:@"Bridge Java vào game (bản beta không khuyến khích dùng)"]) { self.listMessage.text = hrz_tr(@"Cần bật Fabric và đóng hẳn app rồi mở lại. Bridge còn thiếu chức năng; hãy thử trên world sao lưu.", @"Enable Fabric and fully restart the app. The bridge is incomplete; test on a backed-up world."); }
    else if ([sender.kind isEqualToString:@"settings"] && [sender.identifier isEqualToString:@"RAM Java 512 / 256 MiB (bản beta không khuyến khích dùng)"]) { self.listMessage.text = hrz_tr(@"Chỉ đổi giới hạn heap Java thử nghiệm, không phải RAM tổng. Đóng hẳn app để áp dụng; tăng RAM có thể gây crash.", @"Changes only the experimental Java heap limit, not total RAM. Restart the app; increasing it may cause crashes."); }
    else if ([sender.kind isEqualToString:@"settings"] && [sender.identifier isEqualToString:@"Giảm lag: độ phân giải động (bản beta không khuyến khích dùng)"]) { self.listMessage.text = sender.on ? hrz_tr(@"Cần đặt Resolution Scale dưới 100% và GPU hỗ trợ đo; hình có thể kém nét. Không đảm bảo hết lag.", @"Requires Resolution Scale below 100% and GPU timing support. Images may be less sharp; lag may remain.") : hrz_tr(@"Đã tắt độ phân giải động; áp dụng khi Play.", @"Dynamic resolution disabled; applies when you press Play."); }
    else if ([sender.kind isEqualToString:@"settings"] && [sender.identifier isEqualToString:@"Render FPS thử nghiệm (F3, có thể nóng máy)"]) { self.listMessage.text = hrz_tr(@"Đóng hẳn app và mở lại để áp dụng. F3 hiện render GPU và số lần trình bày, không phải Hz màn hình; có thể nóng máy.", @"Fully restart the app to apply. F3 shows GPU render FPS and present calls, not display Hz. The device may get hot."); }
    else if ([sender.kind isEqualToString:@"settings"] && [sender.identifier isEqualToString:@"FPS Unlock 260 / 60 (bản beta không khuyến khích dùng)"]) { self.listMessage.text = hrz_tr(@"Đã lưu giới hạn FPS. Để thử chế độ không đồng bộ: tắt VSync và tiết kiệm pin; FPS vẫn phụ thuộc màn hình, GPU và nhiệt độ.", @"FPS limit saved. To try unpaced rendering, turn off VSync and battery saving; FPS still depends on the display, GPU and temperature."); }
    else if ([sender.kind isEqualToString:@"settings"] && [sender.identifier isEqualToString:@"Vulkan / MoltenVK (thử nghiệm)"]) { self.listMessage.text = sender.on ? hrz_tr(@"Sẽ thử Vulkan khi Play; lỗi có thể quay về Metal. Chưa đảm bảo chạy được.", @"Vulkan will be tried at Play and may fall back to Metal. It is not guaranteed to work.") : hrz_tr(@"Sẽ dùng Metal khi Play.", @"Metal will be used at Play."); }
    else { self.listMessage.text = hrz_tr(@"Đã lưu. Thay đổi có hiệu lực khi nhấn Play.", @"Saved. Changes apply when you press Play."); }
}

- (void)refreshAccount {
    NSDictionary *reply = content_reply(hrz_account_status());
    NSDictionary *data = [reply[@"data"] isKindOfClass:NSDictionary.class] ? reply[@"data"] : nil;
    NSString *state = [data[@"status"] isKindOfClass:NSString.class] ? data[@"status"] : @"failed";
    NSString *name = [data[@"name"] isKindOfClass:NSString.class] ? data[@"name"] : nil;
    NSString *title = [state isEqualToString:@"signed_in"] ? [NSString stringWithFormat:@"%@ · %@", name ?: hrz_tr(@"Tài khoản", @"Account"), [data[@"provider"] isEqual:@"ely"] ? @"Ely.by" : @"Microsoft"] :
        [state isEqualToString:@"offline_profile"] ? [NSString stringWithFormat:@"%@ · Offline", name ?: @"Offline"] :
        [state isEqualToString:@"failed"] ? hrz_tr(@"Tài khoản · Lỗi", @"Account · Error") :
        [data[@"busy"] boolValue] ? hrz_tr(@"Đang đăng nhập…", @"Signing in…") : hrz_tr(@"Tài khoản", @"Account");
    [self.accountButton setTitle:title forState:UIControlStateNormal];
    NSString *signature = [NSString stringWithFormat:@"%@|%@|%@", state, name ?: @"", data[@"provider"] ?: @""];
    if (![self.skinAccountSignature isEqualToString:signature] || self.skinPreviewPending) { self.skinAccountSignature = signature; [self refreshSkinFace]; }
    if ([state isEqualToString:@"code"]) [self showAccountCode:data force:NO];
    else if (![data[@"busy"] boolValue]) self.shownAccountCode = nil;
}
- (void)refreshSkinFace {
    NSDictionary *reply = content_reply(hrz_skin_face());
    NSDictionary *data = [reply[@"data"] isKindOfClass:NSDictionary.class] ? reply[@"data"] : nil;
    self.skinPreviewSource = [data[@"source"] isKindOfClass:NSString.class] ? data[@"source"] : @"unavailable";
    self.skinPreviewPending = [self.skinPreviewSource isEqualToString:@"account_pending"];
    NSArray *pixels = [data[@"pixels"] isKindOfClass:NSArray.class] ? data[@"pixels"] : nil;
    UIImage *image = nil;
    if (pixels.count == 512) {
        BOOL valid = YES;
        for (id n in pixels) { if (![n isKindOfClass:NSNumber.class] || [n integerValue] < 0 || [n integerValue] > 255) { valid = NO; break; } }
        if (valid) {
            // Two 8x8 RGBA layers, drawn without smoothing so Minecraft's pixels stay sharp.
            UIGraphicsBeginImageContextWithOptions(CGSizeMake(24,24), NO, 1);
            CGContextRef context = UIGraphicsGetCurrentContext();
            if (context) {
                CGContextSetInterpolationQuality(context, kCGInterpolationNone);
                for (NSUInteger layer=0; layer<2; layer++) for (NSUInteger y=0; y<8; y++) for (NSUInteger x=0; x<8; x++) {
                    NSUInteger i=(layer*64+y*8+x)*4;
                    CGFloat r=[pixels[i] floatValue]/255.0, g=[pixels[i+1] floatValue]/255.0, b=[pixels[i+2] floatValue]/255.0, a=[pixels[i+3] floatValue]/255.0;
                    CGContextSetRGBFillColor(context,r,g,b,a); CGContextFillRect(context,CGRectMake(x*3,y*3,3,3));
                }
                image = UIGraphicsGetImageFromCurrentImageContext();
            }
            UIGraphicsEndImageContext();
        }
    }
    self.localSkinImage=hrz_rgba_image(data[@"rgba"]);
    self.localCapeImage=hrz_rgba_image(data[@"cape"]);
    self.localSkinSlim=[data[@"slim"] boolValue];
    if (!image) image = [UIImage systemImageNamed:@"person.crop.circle"];
    else image = [image imageWithRenderingMode:UIImageRenderingModeAlwaysOriginal];
    [self.accountButton setImage:image forState:UIControlStateNormal];
    if (self.selected == 6) [self reloadContent];
}
- (UIView *)skinPreview {
    UIImage *skin=self.localSkinImage; if (!skin.CGImage) return nil;
    SCNView *view=[[SCNView alloc] initWithFrame:CGRectZero]; view.backgroundColor=UIColor.clearColor; view.autoenablesDefaultLighting=YES;
    view.allowsCameraControl=YES; view.preferredFramesPerSecond=30;
    SCNScene *scene=[SCNScene scene]; SCNNode *root=[SCNNode node]; [scene.rootNode addChildNode:root];
    [root addChildNode:hrz_skin_box(skin,8,8,8,@[HRZ_RECT(8,8,8,8),HRZ_RECT(0,8,8,8),HRZ_RECT(24,8,8,8),HRZ_RECT(16,8,8,8),HRZ_RECT(8,0,8,8),HRZ_RECT(16,0,8,8)],SCNVector3Make(0,28,0))];
    [root addChildNode:hrz_skin_box(skin,8,12,4,@[HRZ_RECT(20,20,8,12),HRZ_RECT(16,20,4,12),HRZ_RECT(32,20,8,12),HRZ_RECT(28,20,4,12),HRZ_RECT(20,16,8,4),HRZ_RECT(28,16,8,4)],SCNVector3Make(0,18,0))];
    if (self.localSkinSlim) {
        [root addChildNode:hrz_skin_box(skin,3,12,4,@[HRZ_RECT(44,20,3,12),HRZ_RECT(40,20,4,12),HRZ_RECT(51,20,3,12),HRZ_RECT(47,20,4,12),HRZ_RECT(44,16,3,4),HRZ_RECT(47,16,3,4)],SCNVector3Make(-5.5,18,0))];
        [root addChildNode:hrz_skin_box(skin,3,12,4,@[HRZ_RECT(36,52,3,12),HRZ_RECT(32,52,4,12),HRZ_RECT(43,52,3,12),HRZ_RECT(39,52,4,12),HRZ_RECT(36,48,3,4),HRZ_RECT(39,48,3,4)],SCNVector3Make(5.5,18,0))];
    } else {
        [root addChildNode:hrz_skin_box(skin,4,12,4,@[HRZ_RECT(44,20,4,12),HRZ_RECT(40,20,4,12),HRZ_RECT(52,20,4,12),HRZ_RECT(48,20,4,12),HRZ_RECT(44,16,4,4),HRZ_RECT(48,16,4,4)],SCNVector3Make(-6,18,0))];
        [root addChildNode:hrz_skin_box(skin,4,12,4,@[HRZ_RECT(36,52,4,12),HRZ_RECT(32,52,4,12),HRZ_RECT(44,52,4,12),HRZ_RECT(40,52,4,12),HRZ_RECT(36,48,4,4),HRZ_RECT(40,48,4,4)],SCNVector3Make(6,18,0))];
    }
    [root addChildNode:hrz_skin_box(skin,4,12,4,@[HRZ_RECT(4,20,4,12),HRZ_RECT(0,20,4,12),HRZ_RECT(12,20,4,12),HRZ_RECT(8,20,4,12),HRZ_RECT(4,16,4,4),HRZ_RECT(8,16,4,4)],SCNVector3Make(-2,6,0))];
    [root addChildNode:hrz_skin_box(skin,4,12,4,@[HRZ_RECT(20,52,4,12),HRZ_RECT(16,52,4,12),HRZ_RECT(28,52,4,12),HRZ_RECT(24,52,4,12),HRZ_RECT(20,48,4,4),HRZ_RECT(24,48,4,4)],SCNVector3Make(2,6,0))];
    [root addChildNode:hrz_skin_box(skin,8.5,8.5,8.5,@[HRZ_RECT(40,8,8,8),HRZ_RECT(32,8,8,8),HRZ_RECT(56,8,8,8),HRZ_RECT(48,8,8,8),HRZ_RECT(40,0,8,8),HRZ_RECT(48,0,8,8)],SCNVector3Make(0,28,0))];
    // Modern skin outer layers, slightly larger than the body to avoid z-fighting.
    [root addChildNode:hrz_skin_box(skin,8.5,12.5,4.5,@[HRZ_RECT(20,36,8,12),HRZ_RECT(16,36,4,12),HRZ_RECT(32,36,8,12),HRZ_RECT(28,36,4,12),HRZ_RECT(20,32,8,4),HRZ_RECT(28,32,8,4)],SCNVector3Make(0,18,0))];
    if (self.localSkinSlim) {
        [root addChildNode:hrz_skin_box(skin,3.5,12.5,4.5,@[HRZ_RECT(44,36,3,12),HRZ_RECT(40,36,4,12),HRZ_RECT(51,36,3,12),HRZ_RECT(47,36,4,12),HRZ_RECT(44,32,3,4),HRZ_RECT(47,32,3,4)],SCNVector3Make(-5.5,18,0))];
        [root addChildNode:hrz_skin_box(skin,3.5,12.5,4.5,@[HRZ_RECT(52,52,3,12),HRZ_RECT(48,52,4,12),HRZ_RECT(59,52,3,12),HRZ_RECT(55,52,4,12),HRZ_RECT(52,48,3,4),HRZ_RECT(55,48,3,4)],SCNVector3Make(5.5,18,0))];
    } else {
        [root addChildNode:hrz_skin_box(skin,4.5,12.5,4.5,@[HRZ_RECT(44,36,4,12),HRZ_RECT(40,36,4,12),HRZ_RECT(52,36,4,12),HRZ_RECT(48,36,4,12),HRZ_RECT(44,32,4,4),HRZ_RECT(48,32,4,4)],SCNVector3Make(-6,18,0))];
        [root addChildNode:hrz_skin_box(skin,4.5,12.5,4.5,@[HRZ_RECT(52,52,4,12),HRZ_RECT(48,52,4,12),HRZ_RECT(60,52,4,12),HRZ_RECT(56,52,4,12),HRZ_RECT(52,48,4,4),HRZ_RECT(56,48,4,4)],SCNVector3Make(6,18,0))];
    }
    [root addChildNode:hrz_skin_box(skin,4.5,12.5,4.5,@[HRZ_RECT(4,36,4,12),HRZ_RECT(0,36,4,12),HRZ_RECT(12,36,4,12),HRZ_RECT(8,36,4,12),HRZ_RECT(4,32,4,4),HRZ_RECT(8,32,4,4)],SCNVector3Make(-2,6,0))];
    [root addChildNode:hrz_skin_box(skin,4.5,12.5,4.5,@[HRZ_RECT(4,52,4,12),HRZ_RECT(0,52,4,12),HRZ_RECT(12,52,4,12),HRZ_RECT(8,52,4,12),HRZ_RECT(4,48,4,4),HRZ_RECT(8,48,4,4)],SCNVector3Make(2,6,0))];
    if (self.localCapeImage) {
        UIImage *cape=self.localCapeImage;
        [root addChildNode:hrz_skin_box(cape,10,16,0.5,@[HRZ_RECT(1,1,10,16),HRZ_RECT(0,1,1,16),HRZ_RECT(12,1,10,16),HRZ_RECT(11,1,1,16),HRZ_RECT(1,0,10,1),HRZ_RECT(11,0,10,1)],SCNVector3Make(0,16,-2.5))];
    }
    SCNNode *camera=[SCNNode node]; camera.camera=[SCNCamera camera]; camera.camera.usesOrthographicProjection=YES; camera.camera.orthographicScale=21;
    camera.position=SCNVector3Make(0,16,60); [scene.rootNode addChildNode:camera]; view.pointOfView=camera; view.scene=scene;
    if (!UIAccessibilityIsReduceMotionEnabled()) [root runAction:[SCNAction repeatActionForever:[SCNAction rotateByX:0 y:2*M_PI z:0 duration:12]]];
    return view;
}
#undef HRZ_RECT
- (void)showAccountCode:(NSDictionary *)data force:(BOOL)force {
    NSString *code = [data[@"code"] isKindOfClass:NSString.class] ? data[@"code"] : nil;
    NSString *link = [data[@"link"] isKindOfClass:NSString.class] ? data[@"link"] : nil;
    if (!code.length || !link.length || (!force && [self.shownAccountCode isEqualToString:code])) return;
    NSURLComponents *url = [NSURLComponents componentsWithString:link]; NSString *host = url.host.lowercaseString;
    BOOL allowed = [url.scheme.lowercaseString isEqualToString:@"https"] && !url.user && !url.password &&
        ([host isEqualToString:@"microsoft.com"] || [host hasSuffix:@".microsoft.com"] || [host isEqualToString:@"microsoftonline.com"] || [host hasSuffix:@".microsoftonline.com"]);
    UIViewController *presenter = self.window.rootViewController;
    if (!presenter || presenter.presentedViewController) return;
    NSString *message = allowed ? [NSString stringWithFormat:hrz_tr(@"Mã: %@\nMở Microsoft và nhập mã này. Không gửi mã cho người khác.", @"Code: %@\nOpen Microsoft and enter this code. Do not share it with anyone."), code] : hrz_tr(@"Đường dẫn đăng nhập không được nhận diện. Hãy hủy và thử lại.", @"Unrecognized sign-in link. Cancel and try again.");
    UIAlertController *alert = [UIAlertController alertControllerWithTitle:hrz_tr(@"Đăng nhập Microsoft", @"Microsoft sign-in") message:message preferredStyle:UIAlertControllerStyleAlert];
    if (allowed) [alert addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Mở Microsoft", @"Open Microsoft") style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) { (void)action; [UIApplication.sharedApplication openURL:url.URL options:@{} completionHandler:nil]; }]];
    [alert addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Hủy đăng nhập", @"Cancel sign-in") style:UIAlertActionStyleDestructive handler:^(UIAlertAction *action) { (void)action; hrz_account_cancel(); }]];
    [alert addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Đóng", @"Close") style:UIAlertActionStyleCancel handler:nil]];
    self.shownAccountCode = code;
    [presenter presentViewController:alert animated:YES completion:nil];
}
- (void)openAccount:(UIButton *)sender {
    (void)sender;
    NSDictionary *reply = content_reply(hrz_account_status());
    NSDictionary *data = [reply[@"data"] isKindOfClass:NSDictionary.class] ? reply[@"data"] : nil;
    NSString *state = [data[@"status"] isKindOfClass:NSString.class] ? data[@"status"] : @"failed";
    if ([state isEqualToString:@"code"]) { [self showAccountCode:data force:YES]; return; }
    UIViewController *presenter = self.window.rootViewController;
    while (presenter.presentedViewController) presenter = presenter.presentedViewController;
    if (!presenter) return;
    NSString *error = [data[@"error"] isKindOfClass:NSString.class] ? data[@"error"] : @"";
    NSDictionary *messages = @{
        @"ely_otp_needed":hrz_tr(@"Ely.by yêu cầu mã xác thực hai bước. Chọn Ely.by và nhập lại cùng mã 6 số.", @"Ely.by requires two-factor authentication. Select Ely.by and enter the six-digit code."),
        @"ely_otp_invalid":hrz_tr(@"Mã Ely.by phải có đúng 6 chữ số.", @"The Ely.by code must have exactly six digits."),
        @"ely_refused":hrz_tr(@"Ely.by từ chối đăng nhập. Kiểm tra tài khoản, mật khẩu và mã xác thực.", @"Ely.by refused sign-in. Check your username, password and verification code."),
        @"ely_limit":hrz_tr(@"Ely.by yêu cầu thử lại sau.", @"Ely.by asked you to try again later."),
        @"ely_unavailable":hrz_tr(@"Không kết nối được Ely.by. Hãy thử lại sau.", @"Could not connect to Ely.by. Please try again later.")};
    NSString *message = messages[error] ?: ([state isEqualToString:@"failed"] ? hrz_tr(@"Đăng nhập không thành công. Hãy thử lại.", @"Sign-in failed. Please try again.") : hrz_tr(@"Microsoft dùng trang chính thức. Ely.by gửi thông tin đăng nhập trực tiếp đến Ely.by. Offline chỉ dùng cho máy chủ cho phép.", @"Microsoft uses its official sign-in page. Ely.by credentials go directly to Ely.by. Offline profiles work only on servers that allow them."));
    UIAlertController *dialog = [UIAlertController alertControllerWithTitle:hrz_tr(@"Tài khoản", @"Account") message:message preferredStyle:UIAlertControllerStyleAlert];
    __weak HRZLobbyView *weakSelf = self;
    if ([data[@"busy"] boolValue]) {
        [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Hủy đăng nhập", @"Cancel sign-in") style:UIAlertActionStyleDestructive handler:^(UIAlertAction *action) { (void)action; hrz_account_cancel(); [weakSelf refreshAccount]; }]];
    } else {
        [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Chọn tài khoản đã lưu", @"Choose a saved account") style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) { (void)action; [weakSelf showSavedAccounts]; }]];
        if ([data[@"has_profile"] boolValue]) {
            [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Đăng xuất tài khoản hiện tại", @"Sign out of current account") style:UIAlertActionStyleDestructive handler:^(UIAlertAction *action) { (void)action; [weakSelf confirmAccountSignout]; }]];
        }
        [dialog addAction:[UIAlertAction actionWithTitle:@"Microsoft" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) { (void)action; weakSelf.shownAccountCode = nil; hrz_account_microsoft(); [weakSelf refreshAccount]; }]];
        [dialog addAction:[UIAlertAction actionWithTitle:@"Ely.by" style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) { (void)action; [weakSelf showElyLogin]; }]];
        [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Chơi Offline", @"Play Offline") style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) {
            (void)action; HRZLobbyView *view = weakSelf; if (!view) return;
            UIAlertController *name = [UIAlertController alertControllerWithTitle:hrz_tr(@"Tên Offline", @"Offline name") message:hrz_tr(@"3–16 ký tự: chữ cái không dấu, số và dấu gạch dưới.", @"3–16 characters: ASCII letters, digits, and underscores.") preferredStyle:UIAlertControllerStyleAlert];
            [name addTextFieldWithConfigurationHandler:^(UITextField *field) { field.placeholder = hrz_tr(@"Tên Minecraft", @"Minecraft name"); field.autocorrectionType = UITextAutocorrectionTypeNo; field.autocapitalizationType = UITextAutocapitalizationTypeNone; }];
            __weak UIAlertController *weakName = name;
            [name addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Chọn", @"Select") style:UIAlertActionStyleDefault handler:^(UIAlertAction *a) { (void)a; NSString *value = weakName.textFields.firstObject.text ?: @""; if (!hrz_account_offline(value.UTF8String)) { view.detail.text = hrz_tr(@"Tên Offline không hợp lệ.", @"Invalid offline name."); } [view refreshAccount]; }]];
            [name addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Hủy", @"Cancel") style:UIAlertActionStyleCancel handler:nil]];
            UIViewController *p = view.window.rootViewController; while (p.presentedViewController) p = p.presentedViewController;
            [p presentViewController:name animated:YES completion:nil];
        }]];
    }
    [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Đóng", @"Close") style:UIAlertActionStyleCancel handler:nil]];
    [presenter presentViewController:dialog animated:YES completion:nil];
}

- (void)showSavedAccounts {
    NSDictionary *reply = content_reply(hrz_account_profiles());
    NSArray *profiles = [reply[@"data"] isKindOfClass:NSArray.class] ? reply[@"data"] : nil;
    UIViewController *presenter = self.window.rootViewController; while (presenter.presentedViewController) presenter = presenter.presentedViewController;
    if (!presenter) return;
    NSString *message = ![reply[@"ok"] boolValue] ? hrz_tr(@"Không đọc được danh sách tài khoản.", @"Could not read saved accounts.") : profiles.count ? hrz_tr(@"Chọn tài khoản để sử dụng. Tài khoản online có thể cần kết nối mạng.", @"Choose an account. Online accounts may require a network connection.") : hrz_tr(@"Chưa có tài khoản được lưu.", @"No saved accounts.");
    UIAlertController *dialog = [UIAlertController alertControllerWithTitle:hrz_tr(@"Tài khoản đã lưu", @"Saved accounts") message:message preferredStyle:UIAlertControllerStyleAlert];
    __weak HRZLobbyView *weakSelf = self;
    for (id item in profiles) {
        if (![item isKindOfClass:NSDictionary.class]) continue;
        NSString *key = [item[@"key"] isKindOfClass:NSString.class] ? item[@"key"] : nil;
        NSString *name = [item[@"name"] isKindOfClass:NSString.class] ? item[@"name"] : nil;
        NSString *provider = [item[@"provider"] isEqual:@"ely"] ? @"Ely.by" : [item[@"provider"] isEqual:@"offline"] ? @"Offline" : @"Microsoft";
        if (!key.length || !name.length) continue;
        NSString *title = [NSString stringWithFormat:@"%@ · %@%@", name, provider, [item[@"selected"] boolValue] ? @" ✓" : @""];
        [dialog addAction:[UIAlertAction actionWithTitle:title style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) { (void)action; if (!hrz_account_select(key.UTF8String)) weakSelf.detail.text = hrz_tr(@"Không tìm thấy tài khoản; hãy thử lại.", @"Account not found; please try again."); [weakSelf refreshAccount]; }]];
    }
    [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Đóng", @"Close") style:UIAlertActionStyleCancel handler:nil]];
    [presenter presentViewController:dialog animated:YES completion:nil];
}
- (void)confirmAccountSignout {
    UIViewController *presenter = self.window.rootViewController; while (presenter.presentedViewController) presenter = presenter.presentedViewController;
    if (!presenter) return;
    UIAlertController *dialog = [UIAlertController alertControllerWithTitle:hrz_tr(@"Đăng xuất?", @"Sign out?") message:hrz_tr(@"Tài khoản hiện tại sẽ bị xóa khỏi danh sách trên thiết bị này; các tài khoản khác không bị xóa. Bạn có thể cần đăng nhập lại.", @"The current account will be removed from this device; other accounts remain. You may need to sign in again.") preferredStyle:UIAlertControllerStyleAlert];
    __weak HRZLobbyView *weakSelf = self;
    [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Đăng xuất", @"Sign out") style:UIAlertActionStyleDestructive handler:^(UIAlertAction *action) { (void)action; if (!hrz_account_signout()) weakSelf.detail.text = hrz_tr(@"Không thể bắt đầu đăng xuất.", @"Could not start sign-out."); [weakSelf refreshAccount]; }]];
    [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Hủy", @"Cancel") style:UIAlertActionStyleCancel handler:nil]];
    [presenter presentViewController:dialog animated:YES completion:nil];
}

- (void)showElyLogin {
    UIViewController *presenter = self.window.rootViewController;
    while (presenter.presentedViewController) presenter = presenter.presentedViewController;
    if (!presenter) return;
    UIAlertController *dialog = [UIAlertController alertControllerWithTitle:hrz_tr(@"Đăng nhập Ely.by", @"Ely.by sign-in") message:hrz_tr(@"Horizon gửi tài khoản và mật khẩu tới máy chủ Ely.by qua HTTPS. Nếu bật xác thực hai bước, nhập mã 6 số.", @"Horizon sends your username and password to Ely.by over HTTPS. If two-factor authentication is enabled, enter the six-digit code.") preferredStyle:UIAlertControllerStyleAlert];
    [dialog addTextFieldWithConfigurationHandler:^(UITextField *field) {
        field.placeholder = hrz_tr(@"Tên hoặc email Ely.by", @"Ely.by username or email"); field.autocapitalizationType = UITextAutocapitalizationTypeNone;
        field.autocorrectionType = UITextAutocorrectionTypeNo; field.textContentType = UITextContentTypeUsername;
    }];
    [dialog addTextFieldWithConfigurationHandler:^(UITextField *field) {
        field.placeholder = hrz_tr(@"Mật khẩu Ely.by", @"Ely.by password"); field.secureTextEntry = YES; field.textContentType = UITextContentTypePassword;
        field.autocapitalizationType = UITextAutocapitalizationTypeNone; field.autocorrectionType = UITextAutocorrectionTypeNo;
    }];
    [dialog addTextFieldWithConfigurationHandler:^(UITextField *field) {
        field.placeholder = hrz_tr(@"Mã 2FA, nếu có", @"2FA code, if enabled"); field.keyboardType = UIKeyboardTypeNumberPad; field.textContentType = UITextContentTypeOneTimeCode;
    }];
    __weak UIAlertController *weakDialog = dialog; __weak HRZLobbyView *weakSelf = self;
    [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Đăng nhập", @"Sign in") style:UIAlertActionStyleDefault handler:^(UIAlertAction *action) {
        (void)action; NSArray<UITextField *> *fields = weakDialog.textFields; if (fields.count != 3) return;
        NSString *username = fields[0].text ?: @""; NSString *password = fields[1].text ?: @""; NSString *otp = fields[2].text ?: @"";
        BOOL accepted = hrz_account_ely(username.UTF8String, password.UTF8String, otp.UTF8String);
        fields[1].text = @""; fields[2].text = @"";
        HRZLobbyView *view = weakSelf; [view refreshAccount];
        if (!accepted && view) {
            dispatch_async(dispatch_get_main_queue(), ^{
                UIViewController *p = view.window.rootViewController; while (p.presentedViewController) p = p.presentedViewController;
                if (!p) return;
                UIAlertController *error = [UIAlertController alertControllerWithTitle:hrz_tr(@"Thông tin chưa hợp lệ", @"Invalid information") message:hrz_tr(@"Nhập tài khoản và mật khẩu; mã 2FA nếu có phải gồm đúng 6 chữ số.", @"Enter your username and password; a 2FA code must have exactly six digits.") preferredStyle:UIAlertControllerStyleAlert];
                [error addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Đóng", @"Close") style:UIAlertActionStyleCancel handler:nil]]; [p presentViewController:error animated:YES completion:nil];
            });
        }
    }]];
    [dialog addAction:[UIAlertAction actionWithTitle:hrz_tr(@"Hủy", @"Cancel") style:UIAlertActionStyleCancel handler:^(UIAlertAction *action) { (void)action; NSArray<UITextField *> *fields = weakDialog.textFields; if (fields.count == 3) { fields[1].text = @""; fields[2].text = @""; } }]];
    [presenter presentViewController:dialog animated:YES completion:nil];
}

- (void)changeTheme:(UISegmentedControl *)sender {
    if (sender.selectedSegmentIndex < 0 || sender.selectedSegmentIndex > 4) return;
    [NSUserDefaults.standardUserDefaults setInteger:sender.selectedSegmentIndex forKey:@"hrz.lobby.theme"];
    [self applyAppearance];
}
- (void)changeOpacity:(UISlider *)sender {
    [NSUserDefaults.standardUserDefaults setFloat:sender.value forKey:@"hrz.lobby.opacity"];
    [self applyAppearance];
}
- (void)changePlayColor:(UISegmentedControl *)sender {
    if (sender.selectedSegmentIndex < 0 || sender.selectedSegmentIndex > 6) return;
    [NSUserDefaults.standardUserDefaults setInteger:sender.selectedSegmentIndex forKey:@"hrz.lobby.playColor"];
    [self applyAppearance];
}
- (void)changePlayOpacity:(UISlider *)sender {
    [NSUserDefaults.standardUserDefaults setFloat:sender.value forKey:@"hrz.lobby.playOpacity"];
    [self applyAppearance];
}
- (void)applyAppearance {
    NSUserDefaults *d = NSUserDefaults.standardUserDefaults;
    NSInteger theme = [d integerForKey:@"hrz.lobby.theme"]; if (theme < 0 || theme > 4) theme = 0;
    CGFloat opacity = [d objectForKey:@"hrz.lobby.opacity"] ? [d floatForKey:@"hrz.lobby.opacity"] : .75;
    opacity = fmax(.2, fmin(.95, opacity));
    NSArray<UIColor *> *backgrounds = @[rgb(.01,.01,.01),rgb(.025,.12,.28),rgb(.65,.46,.06),rgb(.91,.92,.96),rgb(.10,.09,.16)];
    BOOL light = theme == 2 || theme == 3;
    UIColor *ink = light ? rgb(.08,.08,.13) : UIColor.whiteColor;
    UIColor *muted = light ? rgb(.23,.24,.30) : rgb(.75,.72,.82);
    UIColor *surface = light ? UIColor.whiteColor : (theme == 0 ? rgb(.07,.07,.07) : rgb(.09,.075,.14));
    UIColor *themeAccent = theme == 0 ? rgb(.10,.10,.10) : (theme == 1 ? rgb(.20,.43,.83) : (theme == 2 ? rgb(.72,.45,.04) : rgb(.38,.40,.44)));
    NSInteger buttonColor = [d integerForKey:@"hrz.lobby.playColor"];
    NSArray<UIColor *> *buttonColors = @[themeAccent, rgb(.82,.20,.24), rgb(.15,.42,.85), rgb(.12,.62,.36), rgb(.78,.55,.05), rgb(.52,.36,.82), rgb(.08,.08,.08)];
    if (buttonColor < 0 || buttonColor >= (NSInteger)buttonColors.count) buttonColor = 0;
    UIColor *accent = buttonColors[buttonColor];
    UIColor *buttonInk = buttonColor == 6 ? UIColor.whiteColor : ink;
    self.backgroundColor = backgrounds[theme]; self.rainbow.hidden = theme != 4;
    self.sidebar.backgroundColor = [surface colorWithAlphaComponent:opacity];
    self.card.backgroundColor = [surface colorWithAlphaComponent:opacity];
    self.videoShade.backgroundColor = [UIColor colorWithWhite:0 alpha:(opacity-.2)*.5];
    [self.accountButton setTitleColor:buttonInk forState:UIControlStateNormal]; self.accountButton.tintColor = buttonInk; self.accountButton.backgroundColor = [accent colorWithAlphaComponent:.8];
    self.brand.textColor = ink; self.heading.textColor = ink; self.cardTitle.textColor = ink;
    self.eyebrow.textColor = light ? rgb(.28,.22,.43) : rgb(.67,.55,.86);
    self.detail.textColor = muted; self.cardDetail.textColor = muted; self.listMessage.textColor = muted;
    self.divider.backgroundColor = [muted colorWithAlphaComponent:.35];
    CGFloat playOpacity = [d objectForKey:@"hrz.lobby.playOpacity"] ? [d floatForKey:@"hrz.lobby.playOpacity"] : 1.0;
    self.play.backgroundColor = [accent colorWithAlphaComponent:fmax(.2, fmin(1.0, playOpacity))];
    self.play.layer.borderWidth = (theme == 0 || buttonColor == 6) ? 1 : 0; self.play.layer.borderColor = rgb(.35,.35,.35).CGColor;
    for (UIButton *tab in self.tabs) { [tab setTitleColor:buttonInk forState:UIControlStateNormal]; tab.tintColor = buttonInk; tab.backgroundColor = [accent colorWithAlphaComponent:(tab.tag == self.selected ? .8 : .35)]; tab.layer.borderWidth = (theme == 0 || buttonColor == 6) ? 1 : 0; tab.layer.borderColor = rgb(.3,.3,.3).CGColor; [tab viewWithTag:991].hidden = tab.tag != self.selected || UIAccessibilityIsReduceTransparencyEnabled(); }
    for (UIView *row in self.rows) {
        if ([row isKindOfClass:UISegmentedControl.class]) { UISegmentedControl *seg=(UISegmentedControl *)row; seg.selectedSegmentTintColor = [accent colorWithAlphaComponent:.8]; continue; }
        row.backgroundColor = [surface colorWithAlphaComponent:opacity];
        if ([row isKindOfClass:UILabel.class]) ((UILabel *)row).textColor = ink;
        if ([row isKindOfClass:UIButton.class]) { [(UIButton *)row setTitleColor:buttonInk forState:UIControlStateNormal]; row.backgroundColor = [accent colorWithAlphaComponent:.8]; row.layer.borderWidth = (theme == 0 || buttonColor == 6) ? 1 : 0; row.layer.borderColor = rgb(.3,.3,.3).CGColor; }
        for (UIView *child in row.subviews) {
            if ([child isKindOfClass:UILabel.class]) ((UILabel *)child).textColor = ink;
            if ([child isKindOfClass:UISwitch.class]) ((UISwitch *)child).onTintColor = accent;
            if ([child isKindOfClass:UIStackView.class]) for (UIView *v in ((UIStackView *)child).arrangedSubviews) if ([v isKindOfClass:UILabel.class]) ((UILabel *)v).textColor = ink;
        }
    }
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
    self.videoLayer.frame = self.bounds; [self.layer insertSublayer:self.videoLayer above:self.rainbow];
    self.videoShade.hidden = NO; [player play]; [self setNeedsLayout];
}
- (void)stopVideo {
    self.videoGeneration++; [self.accountTimer invalidate]; self.accountTimer = nil; [[NSNotificationCenter defaultCenter] removeObserver:self];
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
    if (!presenter) { self.listMessage.text = hrz_tr(@"Không mở được Files.", @"Could not open Files."); return; }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    UIDocumentPickerViewController *picker = [[UIDocumentPickerViewController alloc] initWithDocumentTypes:@[@"public.movie"] inMode:UIDocumentPickerModeImport];
#pragma clang diagnostic pop
    picker.delegate = self; picker.allowsMultipleSelection = NO;
    [presenter presentViewController:picker animated:YES completion:nil];
}
- (void)openCatalog:(UIButton *)sender {
    (void)sender;
    UIViewController *presenter=self.window.rootViewController;
    while (presenter.presentedViewController) presenter=presenter.presentedViewController;
    if (!presenter) { self.listMessage.text=hrz_tr(@"Không mở được trình duyệt Modrinth.", @"Could not open the Modrinth browser."); return; }
    HRZCatalogController *catalog=[HRZCatalogController new];
    catalog.initialCategory=self.selected==2 ? 1 : self.selected==3 ? 2 : 0;
    UINavigationController *navigation=[[UINavigationController alloc] initWithRootViewController:catalog];
    navigation.modalPresentationStyle=UIModalPresentationPageSheet;
    [presenter presentViewController:navigation animated:YES completion:nil];
}
- (void)choosePack:(UIButton *)sender {
    (void)sender; if (self.importingPack || (self.selected != 2 && self.selected != 3)) return;
    UIViewController *presenter=self.window.rootViewController; while (presenter.presentedViewController) presenter=presenter.presentedViewController;
    if (!presenter) return;
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    UIDocumentPickerViewController *picker=[[UIDocumentPickerViewController alloc] initWithDocumentTypes:@[@"public.zip-archive"] inMode:UIDocumentPickerModeImport];
#pragma clang diagnostic pop
    self.packPicker=picker; self.packKind=self.selected == 2 ? @"packs" : @"shaders";
    picker.delegate=self; picker.allowsMultipleSelection=NO; [presenter presentViewController:picker animated:YES completion:nil];
}
- (void)importPackURL:(NSURL *)source kind:(NSString *)kind {
    if (self.importingPack || !source.isFileURL || ![@[@"packs",@"shaders"] containsObject:kind]) return;
    self.importingPack=YES; self.listMessage.text=@"Đang nhập ZIP…"; BOOL scoped=[source startAccessingSecurityScopedResource];
    __weak HRZLobbyView *weakSelf=self;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        NSFileCoordinator *coordinator=[[NSFileCoordinator alloc] initWithFilePresenter:nil];
        __block NSDictionary *result=nil; NSError *error=nil;
        [coordinator coordinateReadingItemAtURL:source options:NSFileCoordinatorReadingWithoutChanges error:&error byAccessor:^(NSURL *url) {
            result=content_reply(hrz_content_import(kind.UTF8String,url.path.UTF8String));
        }];
        if (scoped) [source stopAccessingSecurityScopedResource];
        dispatch_async(dispatch_get_main_queue(), ^{
            HRZLobbyView *view=weakSelf; if (!view) return; view.importingPack=NO;
            NSInteger tab=[kind isEqualToString:@"packs"] ? 2 : 3; if (view.selected != tab) return;
            [view reloadContent];
            if (error || ![result[@"ok"] boolValue]) view.listMessage.text=error.localizedDescription ?: result[@"error"] ?: @"Không nhập được ZIP.";
            else view.listMessage.text=@"Đã nhập ZIP. Bật trong danh sách; khả năng tương thích chưa được kiểm tra.";
        });
    });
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
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)controller { if (controller == self.jarPicker) self.jarPicker = nil; if (controller == self.packPicker) { self.packPicker=nil; self.packKind=nil; } }
- (void)importJarURL:(NSURL *)source {
    if (self.importingJar) return;
    // In diagnostic-enabled builds, import directly into the managed folder. Older builds
    // keep their existing pending-JAR path below; neither path claims the mod is loaded.
    NSDictionary *javaAvailability = content_reply(hrz_content_list("java-mods"));
    if ([javaAvailability[@"ok"] boolValue]) {
        if (![source.pathExtension.lowercaseString isEqualToString:@"jar"]) { self.listMessage.text=@"Chỉ chọn file .jar."; return; }
        self.importingJar=YES; self.listMessage.text=@"Đang nhập JAR; chưa chạy mod…";
        BOOL scoped=[source startAccessingSecurityScopedResource]; __weak HRZLobbyView *weakSelf=self;
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
            NSFileCoordinator *coordinator=[[NSFileCoordinator alloc] initWithFilePresenter:nil];
            __block NSDictionary *result=nil; NSError *error=nil;
            [coordinator coordinateReadingItemAtURL:source options:NSFileCoordinatorReadingWithoutChanges error:&error byAccessor:^(NSURL *url) {
                result=content_reply(hrz_content_import("java-mods",url.path.UTF8String));
            }];
            if (scoped) [source stopAccessingSecurityScopedResource];
            dispatch_async(dispatch_get_main_queue(), ^{
                HRZLobbyView *view=weakSelf; if (!view) return; view.importingJar=NO;
                if (view.selected!=1) return; [view reloadContent];
                view.listMessage.text=error.localizedDescription ?: ([result[@"ok"] boolValue] ? @"Đã nhập JAR vào mods-java; chưa nạp vào game." : (result[@"error"] ?: @"Không nhập được JAR."));
            });
        });
        return;
    }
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
    if (controller == self.packPicker) { NSString *kind=self.packKind; self.packPicker=nil; self.packKind=nil; if (source) [self importPackURL:source kind:kind]; return; }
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
    self.rainbow.frame = self.bounds;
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
    CGFloat accountW = MIN(compact ? 115 : 165, MAX(0,w * .46));
    self.accountButton.frame = CGRectMake(x + w - accountW, top + 10, accountW, 34);
    self.accountButton.titleLabel.font = [UIFont systemFontOfSize:compact ? 10 : 12 weight:UIFontWeightSemibold];
    self.accountButton.titleLabel.lineBreakMode = NSLineBreakByTruncatingTail;
    self.eyebrow.frame = CGRectMake(x, top + 13, MAX(0,w-accountW-8), 14);
    self.heading.frame = CGRectMake(x, top + 31, w, 30);
    self.detail.frame = CGRectMake(x, top + 63, w, 32);
    CGFloat cardY = top + 105, cardH = MIN(compact ? 290 : 250, MAX(0,height - safe.bottom - cardY - 16));
    self.card.frame = CGRectMake(x, cardY, w, cardH);
    self.contentList.frame = CGRectMake(x, cardY, w, MAX(0,height - safe.bottom - cardY - 10));
    self.listMessage.frame = CGRectMake(2,0,w,50);
    CGFloat rowY=55;
    for (UIView *row in self.rows) {
        CGFloat rowHeight = row.tag == 104 ? 210 : 52;
        row.frame=CGRectMake(0,rowY,w,rowHeight);
        if (row.tag != 103 && row.tag != 104) { UISwitch *sw=(UISwitch *)[row viewWithTag:102]; UILabel *name=(UILabel *)[row viewWithTag:101];
            sw.frame=CGRectMake(MAX(0,w-62),10,51,31); name.frame=CGRectMake(12,0,MAX(0,w-80),52); }
        rowY+=rowHeight+7;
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

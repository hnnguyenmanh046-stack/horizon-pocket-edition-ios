#import <AVFoundation/AVFoundation.h>
#import <ReplayKit/ReplayKit.h>
#import <UIKit/UIKit.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <AudioToolbox/AudioToolbox.h>
#import <float.h>
#import <math.h>

@interface HorizonStudioRecorder : NSObject
@property(nonatomic, strong) RPScreenRecorder *recorder;
@property(nonatomic, strong) AVAssetWriter *writer;
@property(nonatomic, strong) AVAssetWriterInput *videoInput;
@property(nonatomic, strong) AVAssetWriterInput *audioInput;
@property(nonatomic, strong) NSURL *outputURL;
@property(nonatomic) BOOL active;
@property(nonatomic) BOOL writerStarted;
@property(nonatomic) NSTimeInterval lastVideoSeconds;
@property(nonatomic) NSTimeInterval sessionStartSeconds;
@end

@implementation HorizonStudioRecorder

- (void)resetWriter {
    self.writer = nil;
    self.videoInput = nil;
    self.audioInput = nil;
    self.writerStarted = NO;
    self.lastVideoSeconds = -DBL_MAX;
    self.sessionStartSeconds = -DBL_MAX;
}

- (BOOL)beginWriterForVideo:(CMSampleBufferRef)sample error:(NSError **)error {
    CVImageBufferRef image = CMSampleBufferGetImageBuffer(sample);
    if (!image) return NO;
    size_t width = CVPixelBufferGetWidth(image);
    size_t height = CVPixelBufferGetHeight(image);
    NSString *name = [NSString stringWithFormat:@"horizon-studio-%@.mp4", NSUUID.UUID.UUIDString];
    self.outputURL = [NSURL fileURLWithPath:[NSTemporaryDirectory() stringByAppendingPathComponent:name]];
    [[NSFileManager defaultManager] removeItemAtURL:self.outputURL error:nil];

    self.writer = [[AVAssetWriter alloc] initWithURL:self.outputURL fileType:AVFileTypeMPEG4 error:error];
    if (!self.writer) return NO;
    NSDictionary *compression = @{
        AVVideoAverageBitRateKey: @(MAX((NSInteger)(width * height * 3), 1500000)),
        AVVideoExpectedSourceFrameRateKey: @30,
        AVVideoMaxKeyFrameIntervalKey: @60,
    };
    NSDictionary *videoSettings = @{
        AVVideoCodecKey: AVVideoCodecTypeH264,
        AVVideoWidthKey: @(width),
        AVVideoHeightKey: @(height),
        AVVideoCompressionPropertiesKey: compression,
    };
    self.videoInput = [AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeVideo outputSettings:videoSettings];
    self.videoInput.expectsMediaDataInRealTime = YES;
    if (![self.writer canAddInput:self.videoInput]) return NO;
    [self.writer addInput:self.videoInput];

    NSDictionary *audioSettings = @{
        AVFormatIDKey: @(kAudioFormatMPEG4AAC),
        AVSampleRateKey: @48000,
        AVNumberOfChannelsKey: @2,
        AVEncoderBitRateKey: @128000,
    };
    self.audioInput = [AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeAudio outputSettings:audioSettings];
    self.audioInput.expectsMediaDataInRealTime = YES;
    if (![self.writer canAddInput:self.audioInput]) return NO;
    [self.writer addInput:self.audioInput];
    return YES;
}

- (void)consumeSample:(CMSampleBufferRef)sample type:(RPSampleBufferType)type {
    if (!self.active || !sample) return;
    if (type == RPSampleBufferTypeAudioMic) return;
    @synchronized (self) {
        if (!self.active) return;
        if (type == RPSampleBufferTypeVideo) {
            NSTimeInterval seconds = CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sample));
            if (!isfinite(seconds)) return;
            // Keep no more than one video frame per 1/30 second. The game renderer is untouched;
            // frames are discarded before AVAssetWriter encodes them.
            if (self.lastVideoSeconds > -DBL_MAX / 2 && seconds - self.lastVideoSeconds < (1.0 / 30.0) - 0.001) return;
            if (!self.writer) {
                NSError *error = nil;
                if (![self beginWriterForVideo:sample error:&error]) {
                    NSLog(@"Studio: could not create 30 FPS MP4 writer: %@", error);
                    self.active = NO;
                    return;
                }
            }
            if (!self.writerStarted) {
                if (![self.writer startWriting]) {
                    NSLog(@"Studio: AVAssetWriter start failed: %@", self.writer.error);
                    self.active = NO;
                    return;
                }
                CMTime pts = CMSampleBufferGetPresentationTimeStamp(sample);
                [self.writer startSessionAtSourceTime:pts];
                self.sessionStartSeconds = seconds;
                self.writerStarted = YES;
            }
            if (self.videoInput.readyForMoreMediaData && [self.videoInput appendSampleBuffer:sample]) {
                self.lastVideoSeconds = seconds;
            } else if (self.writer.status == AVAssetWriterStatusFailed) {
                NSLog(@"Studio: video append failed: %@", self.writer.error);
                self.active = NO;
            }
            return;
        }
        if (type == RPSampleBufferTypeAudioApp && self.writerStarted && self.audioInput.readyForMoreMediaData) {
            NSTimeInterval seconds = CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sample));
            if (isfinite(seconds) && seconds >= self.sessionStartSeconds && ![self.audioInput appendSampleBuffer:sample]
                && self.writer.status == AVAssetWriterStatusFailed) {
                NSLog(@"Studio: audio append failed: %@", self.writer.error);
            }
        }
    }
}

- (BOOL)start {
    if (self.active || self.recorder.isRecording) return NO;
    if (!RPScreenRecorder.sharedRecorder.isAvailable) return NO;
    [self resetWriter];
    self.recorder = RPScreenRecorder.sharedRecorder;
    self.recorder.microphoneEnabled = NO;
    self.active = YES;
    __weak HorizonStudioRecorder *weakSelf = self;
    [self.recorder startCaptureWithHandler:^(CMSampleBufferRef sampleBuffer, RPSampleBufferType sampleType, NSError *error) {
        HorizonStudioRecorder *strongSelf = weakSelf;
        if (!strongSelf) return;
        if (error) {
            NSLog(@"Studio: ReplayKit capture failed: %@", error);
            strongSelf.active = NO;
            return;
        }
        [strongSelf consumeSample:sampleBuffer type:sampleType];
    } completionHandler:^(NSError *error) {
        if (error) {
            NSLog(@"Studio: ReplayKit could not start capture: %@", error);
            weakSelf.active = NO;
        }
    }];
    return YES;
}

- (UIViewController *)topController {
    UIWindow *window = nil;
    for (UIWindow *candidate in UIApplication.sharedApplication.windows) {
        if (candidate.isKeyWindow) { window = candidate; break; }
    }
    UIViewController *controller = window.rootViewController;
    while (controller.presentedViewController) controller = controller.presentedViewController;
    return controller;
}

- (void)presentShareSheet {
    if (!self.outputURL || ![[NSFileManager defaultManager] fileExistsAtPath:self.outputURL.path]) {
        NSLog(@"Studio: no MP4 was produced");
        return;
    }
    UIViewController *presenter = [self topController];
    if (!presenter) { NSLog(@"Studio: cannot present the video share sheet"); return; }
    UIActivityViewController *activity = [[UIActivityViewController alloc] initWithActivityItems:@[self.outputURL] applicationActivities:nil];
    activity.completionWithItemsHandler = ^(UIActivityType type, BOOL completed, NSArray *items, NSError *error) {
        [[NSFileManager defaultManager] removeItemAtURL:self.outputURL error:nil];
        self.outputURL = nil;
    };
    UIPopoverPresentationController *popover = activity.popoverPresentationController;
    if (popover) {
        popover.sourceView = presenter.view;
        popover.sourceRect = CGRectMake(CGRectGetMidX(presenter.view.bounds), CGRectGetMidY(presenter.view.bounds), 1, 1);
        popover.permittedArrowDirections = 0;
    }
    [presenter presentViewController:activity animated:YES completion:nil];
}

- (BOOL)stop {
    if (!self.active && !self.recorder.isRecording) return NO;
    self.active = NO;
    __weak HorizonStudioRecorder *weakSelf = self;
    [self.recorder stopCaptureWithHandler:^(NSError *error) {
        HorizonStudioRecorder *strongSelf = weakSelf;
        if (!strongSelf) return;
        @synchronized (strongSelf) {
            if (error) NSLog(@"Studio: ReplayKit stop failed: %@", error);
            [strongSelf.videoInput markAsFinished];
            [strongSelf.audioInput markAsFinished];
            if (!strongSelf.writerStarted) {
                NSLog(@"Studio: no video frames were captured");
                return;
            }
            [strongSelf.writer finishWritingWithCompletionHandler:^{
                if (strongSelf.writer.status != AVAssetWriterStatusCompleted) {
                    NSLog(@"Studio: MP4 finalize failed: %@", strongSelf.writer.error);
                    return;
                }
                dispatch_async(dispatch_get_main_queue(), ^{ [strongSelf presentShareSheet]; });
            }];
        }
    }];
    return YES;
}

@end

static HorizonStudioRecorder *HorizonRecorderInstance(void) {
    static HorizonStudioRecorder *instance;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{ instance = [HorizonStudioRecorder new]; });
    return instance;
}

int32_t horizon_studio_capture_start(void) {
    __block BOOL started = NO;
    void (^work)(void) = ^{ started = [HorizonRecorderInstance() start]; };
    if (NSThread.isMainThread) work(); else dispatch_sync(dispatch_get_main_queue(), work);
    return started ? 1 : 0;
}

int32_t horizon_studio_capture_stop(void) {
    __block BOOL stopped = NO;
    void (^work)(void) = ^{ stopped = [HorizonRecorderInstance() stop]; };
    if (NSThread.isMainThread) work(); else dispatch_sync(dispatch_get_main_queue(), work);
    return stopped ? 1 : 0;
}

int32_t horizon_studio_capture_active(void) {
    return HorizonRecorderInstance().active ? 1 : 0;
}

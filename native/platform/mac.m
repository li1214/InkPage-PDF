#import <Cocoa/Cocoa.h>
#import <ImageIO/ImageIO.h>
#import <PDFKit/PDFKit.h>

// Small OS bridge. All document, layout, history and canvas code lives in Rust.
void ink_free(void *data) { free(data); }

uint8_t *ink_avif(const uint8_t *bytes, size_t length, uint32_t *width, uint32_t *height) {
    @autoreleasepool {
        NSData *data = [NSData dataWithBytesNoCopy:(void *)bytes length:length freeWhenDone:NO];
        CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)data, NULL);
        if (!source) return NULL;
        NSDictionary *meta = CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(source, 0, NULL));
        double pixels = [meta[(__bridge NSString *)kCGImagePropertyPixelWidth] doubleValue] *
                        [meta[(__bridge NSString *)kCGImagePropertyPixelHeight] doubleValue];
        if (pixels <= 0 || pixels > 64000000) { CFRelease(source); return NULL; }
        NSDictionary *settings = @{
            (__bridge id)kCGImageSourceCreateThumbnailFromImageAlways: @YES,
            (__bridge id)kCGImageSourceCreateThumbnailWithTransform: @YES,
            (__bridge id)kCGImageSourceThumbnailMaxPixelSize: @3000
        };
        CGImageRef img = CGImageSourceCreateThumbnailAtIndex(source, 0, (__bridge CFDictionaryRef)settings);
        CFRelease(source);
        if (!img) return NULL;
        size_t w = CGImageGetWidth(img), h = CGImageGetHeight(img);
        if (!w || !h || w > 3000 || h > 3000) { CGImageRelease(img); return NULL; }
        CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        uint8_t *out = calloc(w*h,4);
        CGContextRef ctx = out ? CGBitmapContextCreate(out, w,h,8,w*4,space,
                                    kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big) : NULL;
        if (ctx) {
            CGContextDrawImage(ctx, CGRectMake(0, 0, w, h), img);
            CGContextRelease(ctx);
            *width = (uint32_t)w;
            *height = (uint32_t)h;
        } else { free(out); out = NULL; }
        CGColorSpaceRelease(space);
        CGImageRelease(img);
        return out;
    }
}

typedef void (*InkReceiver)(int32_t, const char *);
static InkReceiver receiver;
@interface InkBridge : NSObject
@end
static InkBridge *bridge;

@implementation InkBridge
- (void)open:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    NSAppleEventDescriptor *files = [event paramDescriptorForKeyword:keyDirectObject];
    for (NSInteger i=1; i<=files.numberOfItems; i++) {
        NSURL *url = [[files descriptorAtIndex:i] coerceToDescriptorType:typeFileURL].fileURLValue;
        if (url.isFileURL) receiver(0,url.fileSystemRepresentation);
    }
    [NSApp.mainWindow makeKeyAndOrderFront:nil];
}
- (void)quit:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    receiver(9,NULL);
}
- (void)installed:(NSNotification *)event {
    NSAppleEventManager *manager = NSAppleEventManager.sharedAppleEventManager;
    [manager setEventHandler:self andSelector:@selector(open:reply:)
               forEventClass:kCoreEventClass andEventID:kAEOpenDocuments];
    [manager setEventHandler:self andSelector:@selector(quit:reply:)
               forEventClass:kCoreEventClass andEventID:kAEQuitApplication];
}
- (void)action:(NSMenuItem *)item {
    NSInteger tag = item.tag;
    if (NSApp.modalWindow || NSApp.mainWindow.attachedSheet) {
        if (tag==14) [NSApp sendAction:@selector(copy:) to:nil from:item];
        if (tag==15) [NSApp sendAction:@selector(cut:) to:nil from:item];
        if (tag==16) [NSApp sendAction:@selector(paste:) to:nil from:item];
        if (tag==17) [NSApp sendAction:@selector(selectAll:) to:nil from:item];
        return;
    }
    if (tag == 16) {
        NSString *value = [NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString];
        if (value) receiver(16,value.UTF8String);
    } else receiver((int32_t)tag,NULL);
}
@end

// Register before the initial Finder open event, before winit starts the run loop.
void ink_prepare(InkReceiver callback) {
    @autoreleasepool {
        receiver = callback;
        bridge = [InkBridge new];
        [NSNotificationCenter.defaultCenter addObserver:bridge selector:@selector(installed:)
             name:NSApplicationWillFinishLaunchingNotification object:nil];
    }
}

static NSMenu *section(NSMenu *bar, NSString *title) {
    NSMenuItem *top = [bar addItemWithTitle:title action:nil keyEquivalent:@""];
    NSMenu *menu = [[NSMenu alloc] initWithTitle:title];
    top.submenu = menu;
    return menu;
}
static void standard(NSMenu *menu, NSString *title, NSString *key, SEL action) {
    [menu addItemWithTitle:title action:action keyEquivalent:key];
}
static void command(NSMenu *menu, NSString *title, NSString *key, NSInteger tag) {
    NSMenuItem *item = [menu addItemWithTitle:title action:@selector(action:) keyEquivalent:key.lowercaseString];
    item.keyEquivalentModifierMask = NSEventModifierFlagCommand |
        ([key isEqualToString:key.lowercaseString] ? 0 : NSEventModifierFlagShift);
    item.tag = tag;
    item.target = bridge;
}
static void divide(NSMenu *menu) { [menu addItem:NSMenuItem.separatorItem]; }
void ink_menu(void) {
    @autoreleasepool {
        NSMenu *bar = [[NSMenu alloc] initWithTitle:@"InkPage PDF"];
        NSMenu *app = section(bar,@"InkPage PDF");
        standard(app,@"关于 InkPage PDF",@"",@selector(orderFrontStandardAboutPanel:));
        divide(app);
        standard(app,@"隐藏 InkPage PDF",@"h",@selector(hide:));
        standard(app,@"隐藏其他应用",@"",@selector(hideOtherApplications:));
        standard(app,@"全部显示",@"",@selector(unhideAllApplications:));
        divide(app);
        command(app,@"退出 InkPage PDF",@"q",9);
        NSMenu *file = section(bar,@"文件");
        command(file,@"打开…",@"o",1);
        command(file,@"新建空白文档",@"n",2);
        command(file,@"追加 PDF…",@"O",3);
        divide(file);
        command(file,@"保存工程…",@"s",4);
        command(file,@"导出 PDF…",@"S",5);
        command(file,@"提取页面…",@"",10);
        command(file,@"打印…",@"p",6);
        divide(file);
        command(file,@"返回首页",@"H",7);
        command(file,@"关闭窗口",@"w",9);
        NSMenu *edit = section(bar,@"编辑");
        command(edit,@"撤销",@"z",11);
        command(edit,@"重做",@"Z",12);
        divide(edit);
        command(edit,@"剪切",@"x",15);
        command(edit,@"拷贝",@"c",14);
        command(edit,@"粘贴",@"v",16);
        command(edit,@"全选",@"a",17);
        divide(edit);
        command(edit,@"查找…",@"f",13);
        NSMenu *view = section(bar,@"显示");
        command(view,@"放大",@"=",20);
        command(view,@"缩小",@"-",21);
        command(view,@"适合页面",@"0",22);
        command(view,@"适合宽度",@"",23);
        divide(view);
        standard(view,@"切换全屏",@"",@selector(toggleFullScreen:));
        NSMenu *window = section(bar,@"窗口");
        standard(window,@"最小化",@"m",@selector(performMiniaturize:));
        standard(window,@"缩放",@"",@selector(performZoom:));
        NSApp.windowsMenu = window;
        NSMenu *help = section(bar,@"帮助");
        command(help,@"快捷键与使用说明",@"",18);
        NSApp.mainMenu = bar;
    }
}
double ink_click_interval(void) { return NSEvent.doubleClickInterval; }

bool ink_pointer(double *x, double *y) {
    NSWindow *window=NSApp.mainWindow;
    NSView *view=window.contentView;
    if (!view) return false;
    NSPoint local=[view convertPoint:window.mouseLocationOutsideOfEventStream fromView:nil];
    *x=local.x;
    *y=view.isFlipped ? local.y : NSHeight(view.bounds)-local.y;
    return true;
}

#ifdef INKPAGE_QA
// Exercise the registered AppKit drop destination and winit file conversion.
// A uniquely named pasteboard never replaces the user's clipboard.
@interface InkTestDrag : NSObject
@property (strong) NSPasteboard *draggingPasteboard;
@end
@implementation InkTestDrag
@end

bool ink_test_drop(const char *file) {
    @autoreleasepool {
        NSString *path=[NSString stringWithUTF8String:file];
        if (!path || ![NSFileManager.defaultManager fileExistsAtPath:path]) return false;
        for (NSWindow *window in NSApp.windows) {
            id<NSDraggingDestination> target=(id)window.delegate;
            if (!window.visible || ![(NSObject *)target respondsToSelector:@selector(performDragOperation:)]) continue;
            InkTestDrag *sender=[InkTestDrag new];
            NSPasteboard *board=[NSPasteboard pasteboardWithUniqueName];
            sender.draggingPasteboard=board;
            [board writeObjects:@[[NSURL fileURLWithPath:path]]];
            id<NSDraggingInfo> info=(id)sender;
            BOOL ok=[target draggingEntered:info] && [target prepareForDragOperation:info]
                    && [target performDragOperation:info];
            if (ok) [target concludeDragOperation:info];
            [board releaseGlobally];
            if (ok) fprintf(stderr,"INKPAGE_QA_FILE_URL_DROP\n");
            return ok;
        }
        return false;
    }
}
void ink_test_menu(int32_t tag) {
    for (NSMenuItem *item in NSApp.mainMenu.itemArray) {
        NSInteger idx=[item.submenu indexOfItemWithTag:tag];
        if (idx>=0 && idx!=NSNotFound && item.submenu) {
            [item.submenu performActionForItemAtIndex:idx];
            return;
        }
    }
}
// Test builds may only cancel the real system panel. No scripted confirmation.
static NSTimer *cancelPanel(void) {
    __block unsigned ticks = 0;
    NSTimer *ticker=[NSTimer timerWithTimeInterval:0.10 repeats:YES block:^(NSTimer *timer) {
        ticks++;
        NSWindow *modal=NSApp.modalWindow;
        if (modal && modal.visible && ticks >= 6) {
            fprintf(stderr,"INKPAGE_QA_PRINT_CANCEL %s\n",modal.className.UTF8String);
            [NSApp abortModal];
            [timer invalidate];
        } else if (ticks>120) {
            [timer invalidate];
            [NSApp abortModal];
        }
    }];
    [[NSRunLoop mainRunLoop] addTimer:ticker forMode:NSRunLoopCommonModes];
    [[NSRunLoop mainRunLoop] addTimer:ticker forMode:NSModalPanelRunLoopMode];
    return ticker;
}
#endif
int32_t ink_print(const uint8_t *bytes, size_t length, const char *title) {
    @autoreleasepool {
        @try {
            // PDFKit can keep the stream beyond the modal panel's lifetime.
            PDFDocument *document = [[PDFDocument alloc] initWithData:[NSData dataWithBytes:bytes length:length]];
            if (!document.pageCount) return -1;
            NSPrintInfo *info = [NSPrintInfo.sharedPrintInfo copy];
            info.jobDisposition = NSPrintSpoolJob;
            NSPrintOperation *op = [document printOperationForPrintInfo:info
                    scalingMode:kPDFPrintPageScaleDownToFit autoRotate:YES];
            if (!op) return -1;
            op.showsPrintPanel = YES;
            op.showsProgressPanel = YES;
            op.jobTitle = [NSString stringWithUTF8String:title];
            op.printPanel.options |= NSPrintPanelShowsPageRange | NSPrintPanelShowsCopies |
                                     NSPrintPanelShowsOrientation | NSPrintPanelShowsPreview;
#ifdef INKPAGE_QA
            NSTimer *timer=cancelPanel();
#endif
            BOOL submitted=[op runOperation];
#ifdef INKPAGE_QA
            [timer invalidate];
#endif
            return submitted ? 1 : 0;
        } @catch (NSException *ex) { return -1; }
    }
}

// Launch ONLY the supplied executable, with a disposable profile. Observe its
// layer-zero window's size and pid, never the user's screen contents.
#import <Cocoa/Cocoa.h>
#import <CoreGraphics/CoreGraphics.h>
#import <unistd.h>

static double now(void) { return NSProcessInfo.processInfo.systemUptime; }

static BOOL onScreen(pid_t pid) {
    @autoreleasepool {
        NSArray *rows=CFBridgingRelease(CGWindowListCopyWindowInfo(
            kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID));
        for (NSDictionary *row in rows) {
            if ([row[(id)kCGWindowOwnerPID] intValue]!=pid || [row[(id)kCGWindowLayer] intValue]!=0) continue;
            CGRect box;
            if (CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)row[(id)kCGWindowBounds], &box) &&
                CGRectGetWidth(box)>=900 && CGRectGetHeight(box)>=560) return YES;
        }
        return NO;
    }
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc!=4) return 1;
        NSString *exe = [NSString stringWithUTF8String:argv[1]];
        NSString *home = [NSString stringWithUTF8String:argv[2]];
        NSString *file = [NSString stringWithUTF8String:argv[3]];
        BOOL old = [NSFileManager.defaultManager fileExistsAtPath:
            [[[exe stringByDeletingLastPathComponent] stringByDeletingLastPathComponent]
                stringByAppendingPathComponent:@"Resources/app.asar"]];
        NSString *recent=[home stringByAppendingPathComponent:@"Library/Application Support/InkPage PDF/recent-files.json"];
        if ([NSFileManager.defaultManager fileExistsAtPath:recent]) return 2;
        NSTask *child=[NSTask new];
        child.executableURL=[NSURL fileURLWithPath:exe];
        NSMutableDictionary *env=[NSProcessInfo.processInfo.environment mutableCopy];
        env[@"HOME"]=home;
        env[@"CFFIXED_USER_HOME"]=home;
        child.environment=env;
        child.arguments=old ? @[[@"--user-data-dir=" stringByAppendingString:home]] :
            (file.length ? @[file] : @[]);
        NSError *error=nil;
        double start=now();
        if (![child launchAndReturnError:&error]) { NSLog(@"%@",error); return 3; }
        pid_t pid=child.processIdentifier;
        while (child.running && now()-start<25 && !onScreen(pid)) usleep(5000);
        double elapsed=now()-start;
        BOOL ok=child.running && onScreen(pid);
        if (ok && file.length && !old) {
            while (child.running && now()-start<30 && ![NSFileManager.defaultManager fileExistsAtPath:recent]) usleep(15000);
            NSData *data=[NSData dataWithContentsOfFile:recent];
            NSArray *files=data ? [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL] : nil;
            ok=files.count && [files[0][@"path"] isEqualToString:file];
        }
        printf("LAUNCH %.2f ms  pid=%d  shown=%d  file=%d\n",elapsed*1000,pid,ok,file.length>0);
        fflush(stdout);
        if (child.running) {
            usleep(155000);
            NSRunningApplication *instance=[NSRunningApplication runningApplicationWithProcessIdentifier:pid];
            [instance terminate];
            double end=now()+4;
            while (child.running && now()<end) usleep(10000);
            if (child.running) {
                // The child has no user document or outstanding edits.
                fprintf(stderr,"QUIT_TIMEOUT\n");
                [child terminate];
                if (!old) ok=NO;
            }
            [child waitUntilExit];
        }
        return ok?0:4;
    }
}

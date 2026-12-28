// Ask Launch Services to send real open-document events to the supplied app.
// Use a new process and disposable profile. Don't target a user session.
#import <Cocoa/Cocoa.h>

static void tick(void) {
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.03]];
}
static double now(void) { return NSProcessInfo.processInfo.systemUptime; }

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc!=5) return 1;
        NSString *app=[NSString stringWithUTF8String:argv[1]];
        NSString *dir=[NSString stringWithUTF8String:argv[2]];
        NSString *recent=[dir stringByAppendingPathComponent:@"Library/Application Support/InkPage PDF/recent-files.json"];
        if ([NSFileManager.defaultManager fileExistsAtPath:recent]) return 2;
        NSString *bundle=@"io.github.li1214.inkpagepdf";
        if ([NSRunningApplication runningApplicationsWithBundleIdentifier:bundle].count) {
            NSLog(@"Skipped Launch Services check because another session is active");
            return 77;
        }
        NSRunningApplication *instance=nil;
        BOOL ok=YES;
        for (int i=3;i<=4;i++) {
            NSString *file=[NSString stringWithUTF8String:argv[i]];
            NSWorkspaceOpenConfiguration *cfg=[NSWorkspaceOpenConfiguration configuration];
            cfg.activates=NO;
            cfg.addsToRecentItems=NO;
            cfg.createsNewApplicationInstance=(i==3);
            cfg.environment=@{@"HOME":dir,@"CFFIXED_USER_HOME":dir};
            __block BOOL complete=NO;
            __block NSRunningApplication *child=nil;
            [NSWorkspace.sharedWorkspace openURLs:@[[NSURL fileURLWithPath:file]]
              withApplicationAtURL:[NSURL fileURLWithPath:app] configuration:cfg
              completionHandler:^(NSRunningApplication *launched, NSError *error) {
                if (error) NSLog(@"%@",error);
                child=launched;
                complete=YES;
            }];
            double end=now()+18;
            while (!complete && now()<end) tick();
            if (!child || ![child.bundleURL.path isEqualToString:app] ||
                (instance && child.processIdentifier!=instance.processIdentifier)) {
                NSLog(@"Unexpected launch %@",child);
                ok=NO; break;
            }
            instance=child;
            ok=NO;
            while (now()<end) {
                NSData *data=[NSData dataWithContentsOfFile:recent];
                NSArray *files=data ? [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL] : nil;
                if (files.count && [[files[0][@"path"] stringByResolvingSymlinksInPath] isEqualToString:file.stringByResolvingSymlinksInPath]) { ok=YES; break; }
                tick();
            }
            NSLog(@"Open event %d: pid=%d, file=%d",i-2,child.processIdentifier,ok);
            if (!ok) break;
        }
        if (instance) {
            [instance terminate];
            double end=now()+5;
            while (!instance.terminated && now()<end) tick();
            if (!instance.terminated) ok=NO;
        }
        return ok?0:3;
    }
}

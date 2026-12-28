// Generate a native macOS PDF, then independently read and render the editor's output.
#import <Cocoa/Cocoa.h>
#import <CoreText/CoreText.h>
#import <PDFKit/PDFKit.h>

static void text(CGContextRef ctx, CGFloat x, CGFloat y, NSString *value, CGFloat size) {
    CTFontRef face = CTFontCreateWithName(CFSTR("PingFangSC-Regular"), size, nil);
    CGColorRef color = CGColorCreateGenericRGB(0.10, 0.16, 0.22, 1.0);
    NSDictionary *attrs = @{
        (__bridge id)kCTFontAttributeName: (__bridge id)face,
        (__bridge id)kCTForegroundColorAttributeName: (__bridge id)color
    };
    NSAttributedString *line = [[NSAttributedString alloc] initWithString:value attributes:attrs];
    CTLineRef run = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)line);
    CGContextSetTextMatrix(ctx, CGAffineTransformIdentity);
    CGContextSetTextPosition(ctx, x, y);
    CTLineDraw(run, ctx);
    CFRelease(run);
    CFRelease(face);
    CGColorRelease(color);
}

static BOOL fixture(NSURL *file, NSString *customer) {
    CGRect box = CGRectMake(0, 0, 595, 842);
    CGContextRef ctx = CGPDFContextCreateWithURL((__bridge CFURLRef)file, &box, nil);
    if (!ctx) return NO;
    CGPDFContextBeginPage(ctx, nil);
    CGContextSetRGBFillColor(ctx, 0.88, 0.97, 0.95, 1);
    CGContextFillRect(ctx, CGRectMake(48, 636, 499, 72));
    text(ctx, 48, 748, @"合同确认单", 24);
    text(ctx, 65, 667, @"客户名称", 14);
    text(ctx, 181, 667, customer, 16);
    text(ctx, 48, 590, @"项目编号   Mac-Office-2026", 13);
    text(ctx, 48, 550, @"交付前请确认品名、数量与金额。", 13);
    text(ctx, 48, 180, @"本页信息均为虚构，仅用于功能验证。", 11);
    CGPDFContextEndPage(ctx);
    CGPDFContextClose(ctx);
    CGContextRelease(ctx);
    return YES;
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc != 2 && argc != 3) return 1;
        NSURL *file = [NSURL fileURLWithPath:[NSString stringWithUTF8String:argv[1]]];
        BOOL verify = argc == 3;
        NSString *customer = @"松岚工作室";
        if (!verify && !fixture(file, customer)) return 2;
        PDFDocument *pdf = [[PDFDocument alloc] initWithURL:file];
        NSString *content = pdf.string;
        NSLog(@"PDFKit page count %ld: %@", (long)pdf.pageCount, content);
        NSString *wanted = verify ? @"沐光工作室" : customer;
        if (pdf.pageCount != 1 || ![content containsString:wanted] ||
            (verify && [content containsString:customer]) ||
            ![content containsString:@"交付前请确认"] || ![content containsString:@"客户名称"] ||
            ![content containsString:@"项目编号"]) return 3;
        NSImage *img = [[pdf pageAtIndex:0] thumbnailOfSize:NSMakeSize(650, 920)
                                                   forBox:kPDFDisplayBoxMediaBox];
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithData:img.TIFFRepresentation];
        NSData *data = [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        NSURL *png = [[file URLByDeletingPathExtension] URLByAppendingPathExtension:@"png"];
        if (![data writeToURL:png atomically:YES]) return 4;
    }
    return 0;
}

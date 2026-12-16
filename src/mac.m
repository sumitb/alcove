#import <AppKit/AppKit.h>
#include <stdbool.h>
#import <CoreServices/CoreServices.h>
#import <QuickLookThumbnailing/QuickLookThumbnailing.h>

static NSURL *fileURL(const char *path) {
    return [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
}

static NSString *finderCode(CFStringRef name) {
    id value = CFBridgingRelease(CFPreferencesCopyAppValue(name, CFSTR("com.apple.finder")));
    if ([value isKindOfClass:NSNumber.class]) {
        uint32_t code = CFSwapInt32HostToBig([value unsignedIntValue]);
        return [[NSString alloc] initWithBytes:&code length:4 encoding:NSASCIIStringEncoding];
    }
    return [value isKindOfClass:NSString.class] ? value : nil;
}

uint32_t alcove_search_scope(bool last) {
    @autoreleasepool {
        NSString *value = finderCode(last ? CFSTR("FXLastSearchScope") : CFSTR("FXDefaultSearchScope"));
        uint32_t code = 0;
        if (value.length != 4 || ![value canBeConvertedToEncoding:NSASCIIStringEncoding]) return 0;
        memcpy(&code, value.UTF8String, sizeof(code));
        return CFSwapInt32BigToHost(code);
    }
}

char *alcove_tab_target(void) {
    @autoreleasepool {
        NSString *domain = @"com.apple.finder";
        NSString *key = finderCode(CFSTR("NewWindowTarget"));
        NSString *home = NSHomeDirectory();
        NSString *path = nil;
        if (![key isKindOfClass:NSString.class] || ![key length]) {
            Boolean exists = false;
            Boolean useHome = CFPreferencesGetAppBooleanValue(CFSTR("NewWindowTargetIsHome"), (__bridge CFStringRef)domain, &exists);
            path = exists && !useHome ? @"/" : home;
        } else if ([key isEqual:@"PfHm"]) path = home;
        else if ([key isEqual:@"PfCm"]) path = @"/";
        else if ([key isEqual:@"PfDe"]) path = [home stringByAppendingPathComponent:@"Desktop"];
        else if ([key isEqual:@"PfDo"]) path = [home stringByAppendingPathComponent:@"Documents"];
        else if ([key isEqual:@"PfID"]) path = [home stringByAppendingPathComponent:@"Library/Mobile Documents/com~apple~CloudDocs"];
        else if (![key isEqual:@"PfAF"] && ![key isEqual:@"PfIP"]) {
            id raw = CFBridgingRelease(CFPreferencesCopyAppValue(CFSTR("NewWindowTargetPath"), (__bridge CFStringRef)domain));
            if ([raw isKindOfClass:NSString.class]) {
                NSURL *url = [NSURL URLWithString:raw];
                if (url.isFileURL && (!url.host.length || [url.host isEqual:@"localhost"])) path = url.path;
                else if ([raw isAbsolutePath]) path = [raw stringByExpandingTildeInPath];
            }
        }
        return path.length ? strdup(path.fileSystemRepresentation) : NULL;
    }
}

bool alcove_airdrop(const char *const *paths, size_t count) {
    static NSSharingService *service;
    service = [NSSharingService sharingServiceNamed:NSSharingServiceNameSendViaAirDrop];
    NSMutableArray *urls = [NSMutableArray array];
    for (size_t i = 0; i < count; i++) [urls addObject:fileURL(paths[i])];
    if (!service) return false;
    if (!count) {
        NSOpenPanel *picker = NSOpenPanel.openPanel;
        picker.title = @"Choose items to AirDrop";
        picker.prompt = @"Continue";
        picker.canChooseFiles = YES;
        picker.canChooseDirectories = YES;
        picker.allowsMultipleSelection = YES;
        if ([picker runModal] != NSModalResponseOK) return true;
        [urls addObjectsFromArray:picker.URLs];
    }
    if (![service canPerformWithItems:urls]) return false;
    [service performWithItems:urls];
    return true;
}

char *alcove_group(const char *path, int mode) {
    @autoreleasepool {
        NSURL *url = fileURL(path);
        if (mode == 3) {
            NSURL *app = [NSWorkspace.sharedWorkspace URLForApplicationToOpenURL:url];
            return app ? strdup(app.lastPathComponent.stringByDeletingPathExtension.UTF8String) : NULL;
        }
        NSDate *date = nil;
        if (mode == 4) {
            MDItemRef item = MDItemCreateWithURL(NULL, (__bridge CFURLRef)url);
            if (item) {
                date = CFBridgingRelease(MDItemCopyAttribute(item, kMDItemLastUsedDate));
                CFRelease(item);
            }
        } else {
            [url getResourceValue:&date forKey:mode == 5 ? NSURLAddedToDirectoryDateKey : NSURLCreationDateKey error:nil];
        }
        if (![date isKindOfClass:NSDate.class]) return NULL;
        return strdup(@((long long)date.timeIntervalSince1970).stringValue.UTF8String);
    }
}

// Called only on the preview worker. The completion block owns its captures if cancelled.
void *alcove_preview(const char *path, size_t edge, size_t *length) {
    @autoreleasepool {
        QLThumbnailGenerator *generator = QLThumbnailGenerator.sharedGenerator;
        QLThumbnailGenerationRequest *request = [[QLThumbnailGenerationRequest alloc] initWithFileAtURL:fileURL(path) size:CGSizeMake(edge,edge) scale:1 representationTypes:QLThumbnailGenerationRequestRepresentationTypeAll];
        dispatch_semaphore_t ready = dispatch_semaphore_create(0);
        __block NSData *data;
        [generator generateBestRepresentationForRequest:request completionHandler:^(QLThumbnailRepresentation *rep, NSError *error) {
            if (rep.CGImage) {
                NSBitmapImageRep *bitmap = [[NSBitmapImageRep alloc] initWithCGImage:rep.CGImage];
                data = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
            }
            dispatch_semaphore_signal(ready);
        }];
        if (dispatch_semaphore_wait(ready, dispatch_time(DISPATCH_TIME_NOW, 3*NSEC_PER_SEC))) {
            [generator cancelRequest:request];
            return NULL;
        }
        if (!data.length) return NULL;
        *length = data.length;
        void *bytes = malloc(*length);
        if (bytes) memcpy(bytes, data.bytes, *length);
        return bytes;
    }
}

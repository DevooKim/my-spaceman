// The menu bar icon for src/status_item/native.blood: NSStatusItem, NSMenu and the images on them.
// Main thread only. Compiled with ARC: objects leave as +1 through CFBridgingRetain, and CFRelease
// gives them back.
#import <AppKit/AppKit.h>

static NSString *string(const uint8_t *bytes, size_t length) {
    return [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding] ?: @"";
}

static NSMenu *menu_of(const void *menu) { return (__bridge NSMenu *)menu; }
static NSMenuItem *item_of(const void *item) { return (__bridge NSMenuItem *)item; }
static NSStatusItem *status_of(const void *item) { return (__bridge NSStatusItem *)item; }

// The target of every item: it says which one was chosen by the item's tag.
@interface SpacemanMenuTarget : NSObject
@end

@implementation SpacemanMenuTarget {
  @public
    void (*callback)(uint64_t, int64_t);
    uint64_t context;
}
- (void)choose:(NSMenuItem *)item { callback(context, item.tag); }
@end

// A menu item does not retain its target.
static SpacemanMenuTarget *g_target;

const void *sp_menu_new(const uint8_t *title, size_t length, void (*callback)(uint64_t, int64_t), uint64_t context) {
    @autoreleasepool {
        g_target = [SpacemanMenuTarget new];
        g_target->callback = callback;
        g_target->context = context;
        return CFBridgingRetain([[NSMenu alloc] initWithTitle:string(title, length)]);
    }
}

void sp_menu_add(const void *menu, const void *item) {
    @autoreleasepool { [menu_of(menu) addItem:item_of(item)]; }
}

void sp_menu_insert(const void *menu, const void *item, int64_t index) {
    @autoreleasepool { [menu_of(menu) insertItem:item_of(item) atIndex:index]; }
}

void sp_menu_remove(const void *menu, const void *item) {
    @autoreleasepool { [menu_of(menu) removeItem:item_of(item)]; }
}

int64_t sp_menu_index(const void *menu, const void *item) { return [menu_of(menu) indexOfItem:item_of(item)]; }

const void *sp_menu_label(void) {
    @autoreleasepool {
        NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:@"" action:nil keyEquivalent:@""];
        item.enabled = NO;
        return CFBridgingRetain(item);
    }
}

const void *sp_menu_action(const uint8_t *title, size_t length, const uint8_t *key, size_t key_length, int64_t tag) {
    @autoreleasepool {
        NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:string(title, length)
                                                      action:@selector(choose:)
                                               keyEquivalent:string(key, key_length)];
        item.target = g_target;
        item.tag = tag;
        return CFBridgingRetain(item);
    }
}

const void *sp_menu_separator(void) {
    @autoreleasepool { return CFBridgingRetain(NSMenuItem.separatorItem); }
}

const void *sp_menu_header(const uint8_t *title, size_t length) {
    @autoreleasepool { return CFBridgingRetain([NSMenuItem sectionHeaderWithTitle:string(title, length)]); }
}

void sp_menu_item_set_title(const void *item, const uint8_t *title, size_t length) {
    @autoreleasepool { item_of(item).title = string(title, length); }
}

void sp_menu_item_set_tag(const void *item, int64_t tag) { item_of(item).tag = tag; }
void sp_menu_item_set_hidden(const void *item, bool hidden) { item_of(item).hidden = hidden; }

void sp_menu_item_set_checked(const void *item, bool checked) {
    item_of(item).state = checked ? NSControlStateValueOn : NSControlStateValueOff;
}

void sp_menu_item_set_tooltip(const void *item, const uint8_t *text, size_t length) {
    @autoreleasepool { item_of(item).toolTip = string(text, length); }
}

void sp_menu_item_use_option(const void *item) { item_of(item).keyEquivalentModifierMask = NSEventModifierFlagOption; }

// `text` in the menu font, its last `hint` UTF-16 units muted.
void sp_menu_item_set_hinted_title(const void *item, const uint8_t *text, size_t length, uint64_t hint) {
    @autoreleasepool {
        NSMutableAttributedString *title =
            [[NSMutableAttributedString alloc] initWithString:string(text, length)
                                                   attributes:@{NSFontAttributeName : [NSFont menuFontOfSize:0]}];
        [title addAttribute:NSForegroundColorAttributeName
                      value:NSColor.secondaryLabelColor
                      range:NSMakeRange(title.length - hint, hint)];
        item_of(item).attributedTitle = title;
    }
}

// `text` in the menu font, then `icons` (NSImage) at `size`, centred on its cap height, with a
// thin space between them.
void sp_menu_item_set_icon_title(const void *item, const uint8_t *text, size_t length, CFArrayRef icons, double size) {
    @autoreleasepool {
        NSFont *font = [NSFont menuFontOfSize:0];
        NSDictionary *plain = @{NSFontAttributeName : font};
        NSMutableAttributedString *title = [[NSMutableAttributedString alloc] initWithString:string(text, length)
                                                                                  attributes:plain];
        double y = (font.capHeight - size) / 2.0;
        BOOL first = YES;
        for (NSImage *icon in (__bridge NSArray<NSImage *> *)icons) {
            if (!first) [title appendAttributedString:[[NSAttributedString alloc] initWithString:@"\u2009" attributes:plain]];
            first = NO;
            NSTextAttachment *attachment = [NSTextAttachment new];
            attachment.image = icon;
            attachment.bounds = NSMakeRect(0, y, size, size);
            // Built by hand: `+attributedStringWithAttachment:attributes:` only exists on macOS 15+,
            // and the app supports macOS 14. An attachment is the object-replacement character
            // carrying `NSAttachmentAttributeName`, here alongside the menu font.
            unichar character = NSAttachmentCharacter;
            [title appendAttributedString:[[NSAttributedString alloc]
                                              initWithString:[NSString stringWithCharacters:&character length:1]
                                                  attributes:@{
                                                      NSFontAttributeName : font,
                                                      NSAttachmentAttributeName : attachment
                                                  }]];
        }
        item_of(item).attributedTitle = title;
    }
}

const void *sp_menu_app_icon(const void *app) {
    @autoreleasepool { return CFBridgingRetain(((__bridge NSRunningApplication *)app).icon); }
}

const void *sp_menu_app_name(const void *app) {
    @autoreleasepool { return CFBridgingRetain(((__bridge NSRunningApplication *)app).localizedName); }
}

// The icon in the menu bar with `menu` under it, or NULL when it has no button.
const void *sp_status_item_new(const void *menu) {
    @autoreleasepool {
        NSStatusItem *item = [NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
        if (!item.button) return NULL;
        item.menu = menu_of(menu);
        return CFBridgingRetain(item);
    }
}

void sp_status_item_set_visible(const void *item, bool visible) {
    @autoreleasepool {
        if (status_of(item).visible != visible) status_of(item).visible = visible;
    }
}

// The button shows `image`, or without one `title`.
void sp_status_item_show(const void *item, double alpha, const void *image, const uint8_t *title, size_t length) {
    @autoreleasepool {
        NSStatusBarButton *button = status_of(item).button;
        button.alphaValue = alpha;
        button.image = (__bridge NSImage *)image;
        button.title = string(title, length);
    }
}

// No tooltip for an empty `text`.
void sp_status_item_set_tooltip(const void *item, const uint8_t *text, size_t length) {
    @autoreleasepool { status_of(item).button.toolTip = length ? string(text, length) : nil; }
}

static uint64_t g_kept;
uint64_t sp_status_item_kept(void) { return g_kept; }
void sp_status_item_keep(uint64_t state) { g_kept = state; }

// The width of `text` in AppKit's default font.
double sp_text_width(const uint8_t *text, size_t length) {
    @autoreleasepool { return [string(text, length) sizeWithAttributes:nil].width; }
}

typedef struct {
    NSRect frame;
    double radius, line;
} SpGlyphShape;

// A template image, y up, of `shapes` (outlined, or filled where `line` is 0) and of `labels`
// (NSString) in AppKit's default font, each at its x and `label_y`. AppKit draws it again for each
// scale it shows it at. VoiceOver reads `description`, when there is one.
const void *sp_template_image(double width, double height, const SpGlyphShape *shapes, size_t shape_count,
                              CFArrayRef labels, const double *label_xs, size_t label_count, double label_y,
                              const uint8_t *description, size_t description_length) {
    @autoreleasepool {
        NSData *boxes = [NSData dataWithBytes:shapes length:shape_count * sizeof *shapes];
        NSData *xs = [NSData dataWithBytes:label_xs length:label_count * sizeof *label_xs];
        NSArray<NSString *> *texts = (__bridge NSArray *)labels;
        NSImage *image = [NSImage imageWithSize:NSMakeSize(width, height)
                                        flipped:NO
                                 drawingHandler:^BOOL(NSRect rect) {
                                   (void)rect;
                                   [NSColor.blackColor setStroke];
                                   [NSColor.blackColor setFill];
                                   const SpGlyphShape *shape = boxes.bytes;
                                   for (size_t i = 0; i < shape_count; i++, shape++) {
                                       NSBezierPath *path =
                                           shape->radius > 0 ? [NSBezierPath bezierPathWithRoundedRect:shape->frame
                                                                                               xRadius:shape->radius
                                                                                               yRadius:shape->radius]
                                                             : [NSBezierPath bezierPathWithRect:shape->frame];
                                       if (shape->line > 0) {
                                           path.lineWidth = shape->line;
                                           [path stroke];
                                       } else {
                                           [path fill];
                                       }
                                   }
                                   const double *x = xs.bytes;
                                   for (size_t i = 0; i < label_count; i++)
                                       [texts[i] drawAtPoint:NSMakePoint(x[i], label_y) withAttributes:nil];
                                   return YES;
                                 }];
        image.template = YES;
        if (description_length) image.accessibilityDescription = string(description, description_length);
        return CFBridgingRetain(image);
    }
}

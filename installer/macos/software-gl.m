// For the tests only: lets Boréal draw on a Mac without a graphics processor, such as GitHub's
// machines. Loaded with DYLD_INSERT_LIBRARIES, it takes "accelerated" out of what the window asks of
// OpenGL, and macOS then draws with the processor.
#import <AppKit/AppKit.h>
#import <objc/runtime.h>

typedef id (*Init)(id, SEL, const NSOpenGLPixelFormatAttribute *);
static Init original;

static BOOL hasValue(NSOpenGLPixelFormatAttribute attribute) {
  switch (attribute) {
    case NSOpenGLPFAAuxBuffers:
    case NSOpenGLPFAColorSize:
    case NSOpenGLPFAAlphaSize:
    case NSOpenGLPFADepthSize:
    case NSOpenGLPFAStencilSize:
    case NSOpenGLPFAAccumSize:
    case NSOpenGLPFASampleBuffers:
    case NSOpenGLPFASamples:
    case NSOpenGLPFARendererID:
    case NSOpenGLPFAScreenMask:
    case NSOpenGLPFAOpenGLProfile:
      return YES;
    default:
      return NO;
  }
}

static id withoutAcceleration(id self, SEL name, const NSOpenGLPixelFormatAttribute *wanted) {
  NSOpenGLPixelFormatAttribute kept[64];
  int n = 0;
  while (*wanted != 0 && n < 61) {
    BOOL value = hasValue(*wanted);
    if (*wanted != NSOpenGLPFAAccelerated) {
      kept[n++] = *wanted;
      if (value) kept[n++] = wanted[1];
    }
    wanted += value ? 2 : 1;
  }
  kept[n] = 0;
  return original(self, name, kept);
}

__attribute__((constructor)) static void install(void) {
  Method method = class_getInstanceMethod([NSOpenGLPixelFormat class], @selector(initWithAttributes:));
  original = (Init)method_setImplementation(method, (IMP)withoutAcceleration);
}

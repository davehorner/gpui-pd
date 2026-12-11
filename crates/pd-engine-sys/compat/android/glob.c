#include <glob.h>
#include <dlfcn.h>
#include <string.h>
int pd_android_glob(const char *pattern, int flags, int (*onerror)(const char *, int), glob_t *result) {
    int (*call)(const char *, int, int (*)(const char *, int), glob_t *) = dlsym(RTLD_DEFAULT, "glob");
    memset(result, 0, sizeof(*result));
    return call ? call(pattern, flags, onerror, result) : GLOB_ABORTED;
}
void pd_android_globfree(glob_t *result) {
    void (*call)(glob_t *) = dlsym(RTLD_DEFAULT, "globfree");
    if (call) call(result);
}

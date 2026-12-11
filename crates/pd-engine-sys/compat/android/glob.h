#pragma once
#include_next <glob.h>
int pd_android_glob(const char *, int, int (*)(const char *, int), glob_t *);
void pd_android_globfree(glob_t *);
#define glob pd_android_glob
#define globfree pd_android_globfree

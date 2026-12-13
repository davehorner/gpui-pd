/* MIT. Small Windows directory iterator for the selected ELSE dir object. */
#ifndef GPUI_DIRENT_H
#define GPUI_DIRENT_H
#include <windows.h>
#include <stdlib.h>
#include <stdio.h>
struct dirent {char d_name[4096];};
typedef struct {HANDLE handle;WIN32_FIND_DATAW data;int first;struct dirent entry;} DIR;
static DIR *opendir(const char *path){
    wchar_t pattern[32768];int n=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,path,-1,pattern,32765);
    if(!n)return NULL;pattern[n-1]=L'/';pattern[n]=L'*';pattern[n+1]=0;
    DIR *d=calloc(1,sizeof(*d));if(!d)return NULL;
    d->handle=FindFirstFileW(pattern,&d->data);if(d->handle==INVALID_HANDLE_VALUE){free(d);return NULL;}d->first=1;return d;
}
static struct dirent *readdir(DIR*d){
    if(!d)return NULL;
    if(d->first)d->first=0;else if(!FindNextFileW(d->handle,&d->data))return NULL;
    if(!WideCharToMultiByte(CP_UTF8,0,d->data.cFileName,-1,d->entry.d_name,sizeof(d->entry.d_name),NULL,NULL))return NULL;
    return &d->entry;
}
static int closedir(DIR*d){if(!d)return -1;int result=FindClose(d->handle)?0:-1;free(d);return result;}
#endif

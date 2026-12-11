/* BSD-3-Clause. Minimal Win32 implementation of the POSIX primitives used by
   upstream Pd's soundfile workers and callback scheduler. PDTHREADS=0:
   pd-runtime serializes all Pd API calls across instances itself. */
#ifndef PD_RUNTIME_PTHREAD_H
#define PD_RUNTIME_PTHREAD_H
#include <windows.h>
#include <process.h>
#include <stdlib.h>
#include <errno.h>
#include <time.h>
typedef SRWLOCK pthread_mutex_t;
typedef CONDITION_VARIABLE pthread_cond_t;
typedef struct { HANDLE handle; DWORD id; } pthread_t;
#define PTHREAD_MUTEX_INITIALIZER SRWLOCK_INIT
#define PTHREAD_COND_INITIALIZER CONDITION_VARIABLE_INIT
static int pthread_mutex_init(pthread_mutex_t *m, const void *a) { InitializeSRWLock(m); return 0; }
static int pthread_mutex_destroy(pthread_mutex_t *m) { return 0; }
static int pthread_mutex_lock(pthread_mutex_t *m) { AcquireSRWLockExclusive(m); return 0; }
static int pthread_mutex_trylock(pthread_mutex_t *m) { return TryAcquireSRWLockExclusive(m)?0:EBUSY; }
static int pthread_mutex_unlock(pthread_mutex_t *m) { ReleaseSRWLockExclusive(m); return 0; }
static int pthread_cond_init(pthread_cond_t *c, const void *a) { InitializeConditionVariable(c); return 0; }
static int pthread_cond_destroy(pthread_cond_t *c) { return 0; }
static int pthread_cond_signal(pthread_cond_t *c) { WakeConditionVariable(c); return 0; }
static int pthread_cond_wait(pthread_cond_t *c, pthread_mutex_t *m) { return SleepConditionVariableSRW(c,m,INFINITE,0)?0:EINVAL; }
static int pthread_cond_timedwait(pthread_cond_t *c, pthread_mutex_t *m, const struct timespec *until) {
    struct timespec now; timespec_get(&now,TIME_UTC);
    double ms=(until->tv_sec-now.tv_sec)*1000.0+(until->tv_nsec-now.tv_nsec)/1000000.0;
    DWORD timeout=ms<=0?0:ms>0xfffffffe?0xfffffffe:(DWORD)ms;
    if(SleepConditionVariableSRW(c,m,timeout,0))return 0;
    return GetLastError()==ERROR_TIMEOUT?ETIMEDOUT:EINVAL;
}
struct pd_thread_start { void *(*function)(void *); void *arg; };
static unsigned __stdcall pd_thread_entry(void *raw) {
    struct pd_thread_start start=*(struct pd_thread_start *)raw;free(raw);start.function(start.arg);return 0;
}
static int pthread_create(pthread_t *thread,const void *attr,void *(*function)(void *),void *arg) {
    struct pd_thread_start *start=(struct pd_thread_start *)malloc(sizeof(*start));
    if(!start)return ENOMEM;start->function=function;start->arg=arg;
    unsigned id;thread->handle=(HANDLE)_beginthreadex(0,0,pd_thread_entry,start,0,&id);thread->id=id;
    if(!thread->handle){free(start);return EAGAIN;}return 0;
}
static int pthread_join(pthread_t thread,void **result) { WaitForSingleObject(thread.handle,INFINITE);CloseHandle(thread.handle);if(result)*result=0;return 0; }
static pthread_t pthread_self(void) { pthread_t result={0,GetCurrentThreadId()};return result; }
static int pthread_equal(pthread_t a,pthread_t b) { return a.id==b.id; }
#endif

/* MIT. Embedded pd~ adapter: isolated libpd instances, synchronous 64-frame I/O.
 * This provides patch semantics, not OS process/crash isolation or FIFO latency. */
#include "m_pd.h"
#include "g_canvas.h"
#include "s_stuff.h"
#include "z_libpd.h"
#include <string.h>
#include <stdlib.h>
#include <stdio.h>
#ifdef _WIN32
#include <io.h>
#define close _close
#else
#include <unistd.h>
#endif

#define CHILD_CHANNELS 32
#define CHILD_MESSAGES 64
typedef struct _gpui_child {
    t_object obj;
    t_float signal;
    t_canvas *canvas;
    t_pdinstance *instance, *parent;
    t_printhook print;
    void *patch;
    int inputs, outputs, block;
    float rate;
    t_sample *in[CHILD_CHANNELS], *out[CHILD_CHANNELS];
    float input[64*CHILD_CHANNELS], output[64*CHILD_CHANNELS];
    t_outlet *messages;
    char *pending[CHILD_MESSAGES];
    int count;
    struct _gpui_child *next;
} t_gpui_child;
static t_class *child_class;
static t_gpui_child *children;
static int child_depth;

static t_gpui_child *child_current(void) {
    t_pdinstance *instance=libpd_this_instance();
    for(t_gpui_child *x=children;x;x=x->next)if(x->instance==instance)return x;
    return 0;
}
static void child_print(const char *text) {
    t_gpui_child *x=child_current();if(!x||!x->print)return;
    t_pdinstance *current=libpd_this_instance();
    libpd_set_instance(x->parent);x->print(text);libpd_set_instance(current);
}
/* Called by the generated adapter for upstream [stdout]. */
int gpui_pd_child_stdout(t_symbol *s,int argc,t_atom *argv) {
    t_gpui_child *x=child_current();
    if(!x)return 0;
    if(x->count<CHILD_MESSAGES){
        t_binbuf *b=binbuf_new();t_atom a;SETSYMBOL(&a,s);
        binbuf_add(b,1,&a);binbuf_add(b,argc,argv);
        char *text;int length;binbuf_gettext(b,&text,&length);
        char *copy=malloc(length+1);if(copy){memcpy(copy,text,length);copy[length]=0;x->pending[x->count++]=copy;}
        freebytes(text,length);binbuf_free(b);
    }
    return 1;
}
static void child_flush(t_gpui_child *x) {
    /* Detach before dispatch: an outlet may synchronously stop/restart us. */
    char *pending[CHILD_MESSAGES];int count=x->count;
    memcpy(pending,x->pending,count*sizeof(char*));x->count=0;
    for(int i=0;i<count;i++){
        t_binbuf *b=binbuf_new();binbuf_text(b,pending[i],strlen(pending[i]));
        int n=binbuf_getnatom(b);t_atom *a=binbuf_getvec(b);
        if(n&&a->a_type==A_SYMBOL)outlet_anything(x->messages,atom_getsymbol(a),n-1,a+1);
        binbuf_free(b);free(pending[i]);
    }
}
/* All host entry points are serialized. Drop the parent's Pd lock while
 * creating/deleting an instance (which needs Pd's global class write lock). */
static t_pdinstance *child_leave(int *locked) {
    t_pdinstance *parent=libpd_this_instance();
#if PDTHREADS
    *locked=parent->pd_islocked;
#else
    *locked=0;
#endif
    if(*locked)sys_unlock();return parent;
}
static void child_return(t_pdinstance *parent,int locked) {
    libpd_set_instance(parent);if(locked)sys_lock();
}
static void child_stop(t_gpui_child *x) {
    if(x->instance){
        int locked;t_pdinstance *parent=child_leave(&locked);
        libpd_set_instance(x->instance);
        if(x->patch)libpd_closefile(x->patch);
        x->patch=0;libpd_free_instance(x->instance);x->instance=0;
        child_return(parent,locked);
    }
    for(int i=0;i<x->count;i++)free(x->pending[i]);x->count=0;
}
static void child_start(t_gpui_child *x,int argc,t_atom *argv) {
    const char *filename=0;
    for(int i=0;i<argc;i++){
        const char *arg=atom_getsymbol(argv+i)->s_name;
        if(!strcmp(arg,"-nogui")||!strcmp(arg,"-stderr")||!strcmp(arg,"-noprefs"))continue;
        if(arg[0]=='-'||filename){pd_error(x,"pd~: expected start [-nogui] patch.pd");return;}
        filename=arg;
    }
    if(!filename){pd_error(x,"pd~: start requires a patch filename");return;}
    char directory[MAXPDSTRING],*name;int fd=canvas_open(x->canvas,filename,"",directory,&name,MAXPDSTRING,1);
    if(fd<0){pd_error(x,"pd~: cannot find %s",filename);return;}close(fd);
    char basename[MAXPDSTRING];snprintf(basename,sizeof(basename),"%s",name);
    if(child_depth>=16){pd_error(x,"pd~: child nesting limit (16) reached");return;}
    child_stop(x);
    int locked;t_pdinstance *parent=child_leave(&locked);
    x->parent=parent;x->print=parent->pd_stuff->st_printhook;
    child_depth++;
    x->instance=libpd_new_instance();
    if(x->instance){
        libpd_set_instance(x->instance);libpd_set_printhook(child_print);
        libpd_init_audio(x->inputs,x->outputs,(int)x->rate);
        for(t_namelist *p=parent->pd_stuff->st_searchpath;p;p=p->nl_next)libpd_add_to_search_path(p->nl_string);
        for(t_namelist *p=parent->pd_stuff->st_staticpath;p;p=p->nl_next)libpd_add_to_search_path(p->nl_string);
        libpd_add_to_search_path(directory);
        x->patch=libpd_openfile(basename,directory);
        t_atom on;SETFLOAT(&on,1);libpd_message("pd","dsp",1,&on);
    }
    child_depth--;child_return(parent,locked);
    if(!x->patch){child_stop(x);pd_error(x,"pd~: failed to open %s",filename);}
    else child_flush(x);
}
static void child_control(t_gpui_child *x,t_symbol *s,int argc,t_atom *argv) {
    (void)s;
    if(argc&&argv->a_type==A_SYMBOL){
        t_symbol *command=atom_getsymbol(argv);
        if(command==gensym("start")){child_start(x,argc-1,argv+1);return;}
        if(command==gensym("stop")){child_stop(x);return;}
    }
    pd_error(x,"pd~: expected pd~ start/stop");
}
static void child_message(t_gpui_child *x,t_symbol *receiver,int argc,t_atom *argv) {
    if(!x->instance)return;
    /* Reparse in the child symbol table; never pass parent symbols to it. */
    t_binbuf *b=binbuf_new();binbuf_add(b,argc,argv);char *text;int length;
    binbuf_gettext(b,&text,&length);char destination[MAXPDSTRING];snprintf(destination,sizeof(destination),"%s",receiver->s_name);
    int locked;t_pdinstance *parent=child_leave(&locked);libpd_set_instance(x->instance);
    t_binbuf *copy=binbuf_new();binbuf_text(copy,text,length);
    int n=binbuf_getnatom(copy);t_atom *a=binbuf_getvec(copy);
    if(n&&a->a_type==A_SYMBOL)libpd_message(destination,atom_getsymbol(a)->s_name,n-1,a+1);
    else libpd_message(destination,n==1?"float":"list",n,a);
    binbuf_free(copy);child_return(parent,locked);freebytes(text,length);binbuf_free(b);child_flush(x);
}
static t_int *child_perform(t_int *w) {
    t_gpui_child *x=(t_gpui_child*)w[1];int n=x->block;
    /* Pd may alias inlet/outlet vectors. Capture inputs before clearing outputs. */
    if(n==64)for(int i=0;i<64;i++)for(int j=0;j<x->inputs;j++)x->input[i*x->inputs+j]=x->in[j][i];
    for(int j=0;j<x->outputs;j++)memset(x->out[j],0,n*sizeof(t_sample));
    if(x->instance&&x->patch&&n==64){
        int locked;t_pdinstance *parent=child_leave(&locked);libpd_set_instance(x->instance);
        libpd_process_float(1,x->input,x->output);child_return(parent,locked);
        for(int i=0;i<64;i++)for(int j=0;j<x->outputs;j++)x->out[j][i]=x->output[i*x->outputs+j];
        child_flush(x);
    }
    return w+2;
}
static void child_dsp(t_gpui_child *x,t_signal **sp) {
    x->block=sp[0]->s_n;x->rate=sp[0]->s_sr;
    for(int i=0;i<x->inputs;i++)x->in[i]=sp[i]->s_vec;
    for(int i=0;i<x->outputs;i++)x->out[i]=sp[(x->inputs?x->inputs:1)+i]->s_vec;
    if(x->block!=64)pd_error(x,"pd~: embedded host requires block size 64");
    dsp_add(child_perform,1,x);
}
static void child_free(t_gpui_child *x) {
    child_stop(x);t_gpui_child **p=&children;while(*p&&*p!=x)p=&(*p)->next;if(*p)*p=x->next;
}
static void *child_new(t_symbol *s,int argc,t_atom *argv) {
    (void)s;int inputs=2,outputs=2;
    while(argc>=2){
        const char *flag=atom_getsymbol(argv)->s_name;int value=(int)atom_getfloat(argv+1);
        if(!strcmp(flag,"-ninsig"))inputs=value;
        else if(!strcmp(flag,"-noutsig"))outputs=value;
        else if(strcmp(flag,"-fifo")){pd_error(0,"pd~: unsupported option %s",flag);return 0;}
        argc-=2;argv+=2;
    }
    if(argc||inputs<0||outputs<0||inputs>CHILD_CHANNELS||outputs>CHILD_CHANNELS){pd_error(0,"pd~: channel counts must be 0..32");return 0;}
    t_gpui_child *x=(t_gpui_child*)pd_new(child_class);x->inputs=inputs;x->outputs=outputs;
    x->canvas=canvas_getcurrent();x->rate=sys_getsr();if(x->rate<=0)x->rate=48000;
    x->messages=outlet_new(&x->obj,&s_anything);
    for(int i=1;i<inputs;i++)inlet_new(&x->obj,&x->obj.ob_pd,&s_signal,&s_signal);
    for(int i=0;i<outputs;i++)outlet_new(&x->obj,&s_signal);
    x->next=children;children=x;return x;
}
extern void stdout_setup(void);
void gpui_pd_child_setup(void) {
    stdout_setup();
    child_class=class_new(gensym("pd~"),(t_newmethod)child_new,(t_method)child_free,sizeof(t_gpui_child),CLASS_DEFAULT,A_GIMME,0);
    CLASS_MAINSIGNALIN(child_class,t_gpui_child,signal);
    class_addmethod(child_class,(t_method)child_dsp,gensym("dsp"),A_CANT,0);
    class_addmethod(child_class,(t_method)child_control,gensym("pd~"),A_GIMME,0);
    class_addanything(child_class,child_message);
}

/* Small compatibility layer for the pinned upstream canvas internals.
   All calls run on the AudioWorklet thread, never concurrently with DSP. */
#include "m_pd.h"
#include "g_canvas.h"
#include "m_imp.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

extern t_canvas *gpui_pd_root(void);
typedef struct {
    t_gobj *object;
    t_canvas *owner;
    t_gobj *feedback;
    t_gobj *peak_feedback;
    t_symbol *input_alias;
    int flags;
} t_slot;
#ifdef GPUI_PD_NATIVE
typedef struct {t_slot *entries;unsigned count;int editing,previous_dsp;t_canvas *root;} t_editor_context;
static t_editor_context *context;
#define slots (context->entries)
#define capacity (context->count)
#define transaction (context->editing)
#define dsp_before (context->previous_dsp)
t_canvas *gpui_pd_root(void){return context->root;}
void *gpui_pd_context_new(void){return calloc(1,sizeof(t_editor_context));}
void gpui_pd_context_select(void *value,void *root){context=value;context->root=root;}
void gpui_pd_context_free(void *value){t_editor_context *p=value;free(p->entries);free(p);if(context==p)context=0;}
#else
static t_slot *slots;
static unsigned capacity;
static int transaction, dsp_before;
#endif

static t_slot *slot(unsigned id) { return id && id < capacity && slots[id].object ? slots+id : 0; }
static t_slot *reserve(unsigned id) {
    if (!id || id > 1000000) return 0;
    if (id >= capacity) {
        unsigned next = capacity ? capacity : 128;
        while (next <= id) next *= 2;
        t_slot *memory = (t_slot *)realloc(slots, next * sizeof(*slots));
        if (!memory) return 0;
        memset(memory+capacity, 0, (next-capacity)*sizeof(*slots)); slots=memory; capacity=next;
    }
    return slots+id;
}
static t_canvas *owner(unsigned id) {
    if (!id) return gpui_pd_root();
    t_slot *s=slot(id);
    return s && pd_class(&s->object->g_pd)==canvas_class ? (t_canvas *)s->object : 0;
}
void gpui_pd_editor_reset(void) {
    for (unsigned i=1;i<capacity;i++) if (slots[i].object && slots[i].input_alias)
        pd_unbind(&slots[i].object->g_pd, slots[i].input_alias);
    if (slots) memset(slots,0,capacity*sizeof(*slots));
    transaction=0;
}
int gpui_pd_begin(void) { if (transaction) return -1; dsp_before=canvas_suspend_dsp(); transaction=1; return 0; }
int gpui_pd_end(void) { if (!transaction) return -1; transaction=0; canvas_resume_dsp(dsp_before); return 0; }
int gpui_pd_register(unsigned id,unsigned parent,int index) {
    t_canvas *canvas=owner(parent); t_slot *s=reserve(id);
    if (!canvas || !s || s->object || index<0) return -1;
    t_gobj *object=canvas->gl_list;
    while (object && index--) object=object->g_next;
    if (!object) return -2;
    s->object=object;s->owner=canvas;return 0;
}
int gpui_pd_create(unsigned id,unsigned parent,const char *fragment) {
    t_canvas *canvas=owner(parent); t_slot *s=reserve(id);
    if (!canvas || !s || s->object) return -1;
    t_gobj *tail=canvas->gl_list;while(tail&&tail->g_next)tail=tail->g_next;
    t_binbuf *b=binbuf_new();binbuf_text(b,fragment,strlen(fragment));
    t_pd *boundn=s__N.s_thing,*bounda=gensym("#A")->s_thing;
    s__N.s_thing=&pd_canvasmaker;gensym("#A")->s_thing=0;
    canvas_setcurrent(canvas);binbuf_eval(b,0,0,0);canvas_unsetcurrent(canvas);binbuf_free(b);
    s__N.s_thing=boundn;gensym("#A")->s_thing=bounda;
    t_gobj *created=tail?tail->g_next:canvas->gl_list;
    if (!created || created->g_next) return -2;
    s->object=created;s->owner=canvas;return 0;
}
int gpui_pd_bridge(unsigned id,int flags) {
    t_slot *s=slot(id);if(!s)return -1;if(s->flags)return 0;s->flags=flags;
    char name[80];
    if(flags&3) {
        snprintf(name,sizeof(name),(flags&2)?"__gpui_array_%u":"__gpui_in_%u",id);
        s->input_alias=gensym(name);pd_bind(&s->object->g_pd,s->input_alias);
    }
    if(flags&5) {
        snprintf(name,sizeof(name),"__gpui_out_%u",id);
        t_atom args[4];SETFLOAT(args,0);SETFLOAT(args+1,0);SETSYMBOL(args+2,gensym("s"));SETSYMBOL(args+3,gensym(name));
        t_gobj *tail=s->owner->gl_list;while(tail&&tail->g_next)tail=tail->g_next;
        pd_typedmess(&s->owner->gl_pd,gensym("obj"),4,args);
        s->feedback=tail?tail->g_next:s->owner->gl_list;
        t_object *object=pd_checkobject(&s->object->g_pd),*sink=s->feedback?pd_checkobject(&s->feedback->g_pd):0;
        if(!sink)return -2;
        /* VU outlets report the meter's actual RMS and peak values. Tapping
           its inputs loses receive-symbol updates and the second inlet. */
        if((flags&5)&&object&&obj_noutlets(object)>0) obj_connect(object,0,sink,0);
        if((flags&4)&&object&&obj_noutlets(object)>1) {
            snprintf(name,sizeof(name),"__gpui_out_%u_peak",id);
            SETSYMBOL(args+3,gensym(name));
            tail=s->owner->gl_list;while(tail&&tail->g_next)tail=tail->g_next;
            pd_typedmess(&s->owner->gl_pd,gensym("obj"),4,args);
            s->peak_feedback=tail?tail->g_next:s->owner->gl_list;
            t_object *peak_sink=s->peak_feedback?pd_checkobject(&s->peak_feedback->g_pd):0;
            if(!peak_sink)return -2;
            obj_connect(object,1,peak_sink,0);
        }
    }
    return 0;
}
static int inside(t_canvas *canvas,t_canvas *ancestor) {
    for(;canvas;canvas=canvas->gl_owner)if(canvas==ancestor)return 1;return 0;
}
int gpui_pd_remove(unsigned id) {
    t_slot *s=slot(id);if(!s)return -1;
    t_gobj *object=s->object,*feedback=s->feedback,*peak_feedback=s->peak_feedback;t_canvas *canvas=s->owner;
    t_canvas *child=pd_class(&object->g_pd)==canvas_class?(t_canvas *)object:0;
    for(unsigned i=1;i<capacity;i++)if(slots[i].object && (i==id || (child&&inside(slots[i].owner,child)))) {
        if(slots[i].input_alias)pd_unbind(&slots[i].object->g_pd,slots[i].input_alias);
        memset(slots+i,0,sizeof(*slots));
    }
    if(feedback)glist_delete(canvas,feedback);
    if(peak_feedback)glist_delete(canvas,peak_feedback);
    glist_delete(canvas,object);return 0;
}
int gpui_pd_wire(unsigned source,int outlet,unsigned destination,int inlet,int connect) {
    t_slot *a=slot(source),*b=slot(destination);
    if(!a||!b||a->owner!=b->owner||outlet<0||inlet<0)return -1;
    t_object *from=pd_checkobject(&a->object->g_pd),*to=pd_checkobject(&b->object->g_pd);
    if(!from||!to||outlet>=obj_noutlets(from)||inlet>=obj_ninlets(to))return -2;
    if(connect) {
        if(!canvas_isconnected(a->owner,from,outlet,to,inlet)&&!obj_connect(from,outlet,to,inlet))return -3;
    }else{
        obj_disconnect(from,outlet,to,inlet);
    }
    return 0;
}
int gpui_pd_move(unsigned id,int x,int y) {
    t_slot *s=slot(id);if(!s)return -1;
    if(pd_class(&s->object->g_pd)==garray_class)return 0;
    t_text *text=(t_text *)s->object;
    gobj_displace(s->object,s->owner,x-text->te_xpix,y-text->te_ypix);return 0;
}
int gpui_pd_rename_canvas(unsigned id,const char *name) {
    t_canvas *canvas=owner(id);if(!canvas)return -1;canvas_rename(canvas,gensym(name),0);return 0;
}
int gpui_pd_canvas_message(unsigned id,const char *selector,const char *arguments) {
    t_canvas *canvas=owner(id);if(!canvas)return -1;
    t_binbuf *b=binbuf_new();binbuf_text(b,arguments,strlen(arguments));
    pd_typedmess(&canvas->gl_pd,gensym(selector),binbuf_getnatom(b),binbuf_getvec(b));binbuf_free(b);return 0;
}
int gpui_pd_array_size(unsigned id) {
    t_slot *s=slot(id);int n;t_word *data;
    return s&&pd_class(&s->object->g_pd)==garray_class&&garray_getfloatwords((t_garray *)s->object,&n,&data)?n:-1;
}
int gpui_pd_array_read(unsigned id,float *output,int count) {
    t_slot *s=slot(id);int n;t_word *data;
    if(!s||pd_class(&s->object->g_pd)!=garray_class||!garray_getfloatwords((t_garray *)s->object,&n,&data)||count>n)return -1;
    for(int i=0;i<count;i++)output[i]=data[i].w_float;return 0;
}
int gpui_pd_array_write(unsigned id,const float *input,int count) {
    t_slot *s=slot(id);int n;t_word *data;
    if(!s||pd_class(&s->object->g_pd)!=garray_class||!garray_getfloatwords((t_garray *)s->object,&n,&data)||count>n)return -1;
    for(int i=0;i<count;i++)data[i].w_float=input[i];garray_redraw((t_garray *)s->object);return 0;
}
int gpui_pd_array_config(unsigned id,const char *name,int size,int flags) {
    t_slot *s=slot(id);if(!s||pd_class(&s->object->g_pd)!=garray_class||size<1||size>1000000)return -1;
    t_atom args[4];SETSYMBOL(args,gensym(name));SETFLOAT(args+1,size);SETFLOAT(args+2,flags);SETFLOAT(args+3,0);
    canvas_setcurrent(s->owner);pd_typedmess(&s->object->g_pd,gensym("arraydialog"),4,args);canvas_unsetcurrent(s->owner);return 0;
}
/* Used by tests to prove unchanged object identity and scheduler state survive edits. */
unsigned gpui_pd_object_address(unsigned id){t_slot *s=slot(id);return s?(unsigned)(uintptr_t)s->object:0;}

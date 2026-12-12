#include "z_libpd.h"
#include "g_canvas.h"
#include <stdio.h>
/* Upstream examples deliberately save [output~] at zero. Set the audition
   level through its own receiver, leaving the source file unchanged. */
int gpui_pd_output_level(void *root,float level){
    t_canvas *canvas=root;int count=0;
    for(t_gobj *object=canvas->gl_list;object;object=object->g_next)if(pd_class(&object->g_pd)==canvas_class){
        t_canvas *child=(t_canvas *)object;t_binbuf *text=child->gl_obj.te_binbuf;
        if(text&&binbuf_getnatom(text)>0&&atom_getsymbol(binbuf_getvec(text))==gensym("output~")){
            char receiver[80];snprintf(receiver,sizeof(receiver),"%d-hsl-set",libpd_getdollarzero(child));
            t_symbol *symbol=gensym(receiver);if(symbol->s_thing){pd_float(symbol->s_thing,level);count++;}
        }
        count+=gpui_pd_output_level(child,level);
    }return count;
}

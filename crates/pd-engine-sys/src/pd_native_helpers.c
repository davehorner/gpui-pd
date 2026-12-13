#include "z_libpd.h"
#include "g_canvas.h"
#include <stdio.h>
#include <string.h>
/* Upstream examples deliberately save [output~] at zero. Set the audition
   level through its own receiver, leaving the source file unchanged. */
int gpui_pd_output_level(void *root,float level){
    t_canvas *canvas=root;int count=0;
    for(t_gobj *object=canvas->gl_list;object;object=object->g_next)if(pd_class(&object->g_pd)==canvas_class){
        t_canvas *child=(t_canvas *)object;t_binbuf *text=child->gl_obj.te_binbuf;
        if(text&&binbuf_getnatom(text)>0){
            const char *name=atom_getsymbol(binbuf_getvec(text))->s_name;
            if(!strncmp(name,"else/",5))name+=5;
            const char *suffix=!strcmp(name,"output~")?"hsl-set":
                (!strcmp(name,"out~")||!strcmp(name,"out1~")||!strcmp(name,"out4~")||!strcmp(name,"out8~"))?"set-slider":0;
            if(suffix){
            char receiver[80];snprintf(receiver,sizeof(receiver),"%d-%s",libpd_getdollarzero(child),suffix);
            t_symbol *symbol=gensym(receiver);if(symbol->s_thing){pd_float(symbol->s_thing,level);count++;}
            }
        }
        count+=gpui_pd_output_level(child,level);
    }return count;
}

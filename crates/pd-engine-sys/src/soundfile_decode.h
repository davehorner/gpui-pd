/* MIT. Included after Pd's soundfile implementation, in generated build copies.
 * Reuse its format detection and sample conversion without another decoder. */
#include <stdlib.h>
int gpui_media_decode_pd(const char *path,float **output,size_t *samples,int *channels,int *rate,char *error,size_t error_size){
    t_soundfile sf;soundfile_clear(&sf);sf.sf_headersize=-1;
    int fd=open_soundfile_via_canvas(canvas_getcurrent(),path,&sf,0);
    if(fd<0){snprintf(error,error_size,"%s: %s",path,soundfile_strerror(errno));return 0;}
    size_t frames=sf.sf_bytesperframe>0?(size_t)sf.sf_bytelimit/sf.sf_bytesperframe:0;
    if(sf.sf_nchannels<1||sf.sf_nchannels>64||sf.sf_samplerate<1||frames>32*1024*1024/(size_t)sf.sf_nchannels){sys_close(fd);snprintf(error,error_size,"invalid or oversized sound file");return 0;}
    size_t count=frames*sf.sf_nchannels;
    float *pcm=calloc(count?count:1,sizeof(float));
    unsigned char *bytes=malloc(4096*sf.sf_bytesperframe);t_sample *values=malloc(4096*sf.sf_nchannels*sizeof(t_sample));t_sample *vectors[64];
    if(!pcm||!bytes||!values){free(pcm);free(bytes);free(values);sys_close(fd);snprintf(error,error_size,"not enough memory for sound file");return 0;}
    for(int c=0;c<sf.sf_nchannels;c++)vectors[c]=values+c*4096;
    size_t done=0;
    while(done<frames){
        size_t n=frames-done;if(n>4096)n=4096;
        size_t wanted=n*sf.sf_bytesperframe,got=0;
        while(got<wanted){ssize_t k=read(fd,bytes+got,wanted-got);if(k<=0)break;got+=k;}
        n=got/sf.sf_bytesperframe;if(!n)break;
        soundfile_xferin_sample(&sf,sf.sf_nchannels,vectors,0,bytes,n);
        for(size_t i=0;i<n;i++)for(int c=0;c<sf.sf_nchannels;c++)pcm[(done+i)*sf.sf_nchannels+c]=vectors[c][i];
        done+=n;if(got<wanted)break;
    }
    free(bytes);free(values);sys_close(fd);*output=pcm;*samples=done*sf.sf_nchannels;*channels=sf.sf_nchannels;*rate=sf.sf_samplerate;return 1;
}
void gpui_media_release_pd(float *pcm,size_t samples){(void)samples;free(pcm);}

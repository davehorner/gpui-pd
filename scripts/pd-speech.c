// gpui-pd adapter. Upstream Flite sources remain unchanged.
#include "flite.h"
extern cst_voice *register_cmu_us_kal(const char *);
extern cst_voice *register_cmu_us_kal16(const char *);
static cst_voice *voices[2];
static cst_wave *wave;
int pd_tts_synthesize(const char *text, int profile) {
 if (!voices[0]) { flite_init(); voices[0]=register_cmu_us_kal(0); voices[1]=register_cmu_us_kal16(0); }
 if (wave) { delete_wave(wave); wave=0; }
 cst_voice *voice=voices[profile%2];
 feat_set_float(voice->features,"int_f0_target_mean",90.0f+(profile%8)*17.0f);
 feat_set_float(voice->features,"duration_stretch",1.0f);
 wave=flite_text_to_wave(text,voice);
 return wave ? wave->num_samples : 0;
}
short *pd_tts_samples(void) { return wave ? wave->samples : 0; }
int pd_tts_rate(void) { return wave ? wave->sample_rate : 16000; }
void pd_tts_free(void) { if (wave) { delete_wave(wave); wave=0; } }

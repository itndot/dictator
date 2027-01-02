/* dictator-core: стабильный C API платформенно-независимого ядра Dictator.
 * Потоки: engine — с одного потока за раз; capture push_* — из аудио-потока (без аллокаций/блокировок),
 * read — после остановки аудио; machine — с одного (главного) потока. */
#ifndef DICTATOR_CORE_H
#define DICTATOR_CORE_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
uint32_t dc_version(void);

/* реестр языков (код — тот, что принимает tinyasr; модель — имя файла .tzf в каталоге моделей) */
uint32_t dc_lang_count(void);
const char *dc_lang_code(uint32_t i);
const char *dc_lang_model_file(uint32_t i);
const char *dc_lang_name_ru(uint32_t i);
const char *dc_lang_name_en(uint32_t i);
int32_t dc_lang_region(uint32_t i);      /* 0 Европа, 1 Азия, 2 Ближний Восток и Африка, 3 Америка и Океания */
int32_t dc_lang_find(const char *code);  /* индекс или -1; "uz" -> первый вариант */

/* распознавание */
typedef struct DcEngine DcEngine;
DcEngine *dc_engine_new(const char *models_dir);
void dc_engine_free(DcEngine *e);
void dc_engine_add_dir(DcEngine *e, const char *dir);   /* доп. каталог моделей (после основного) */
int32_t dc_engine_has_model(const DcEngine *e, const char *lang);
void dc_engine_set_threads(DcEngine *e, uint32_t n);
double dc_engine_load(DcEngine *e, const char *lang, char *err, size_t err_len); /* секунды; -1 ошибка */
void dc_engine_unload(DcEngine *e);
int32_t dc_engine_is_loaded(const DcEngine *e);
const char *dc_engine_loaded_file(DcEngine *e);
const char *dc_engine_transcribe(DcEngine *e, const char *lang, const float *pcm, size_t n, char *err, size_t err_len);

/* захват: микс каналов, RMS, ресемплинг в 16 кГц, lock-free ring */
typedef struct Capture DcCapture;
DcCapture *dc_capture_new(double input_rate, uint32_t channels, uint32_t max_seconds);
void dc_capture_free(DcCapture *c);
void dc_capture_push_planar(DcCapture *c, const float *const *chans, uint32_t n_chans, size_t frames);
void dc_capture_push_interleaved(DcCapture *c, const float *data, uint32_t channels, size_t frames);
float dc_capture_level(const DcCapture *c);
size_t dc_capture_available(const DcCapture *c);
int32_t dc_capture_limit_reached(const DcCapture *c);
size_t dc_capture_read(const DcCapture *c, float *out, size_t max);

/* машина состояний */
typedef struct DcMachine DcMachine;
typedef struct { int32_t kind, arg, arg2; } DcCommand;
#define DC_STATE_IDLE 0
#define DC_STATE_RECORDING 1
#define DC_STATE_FINALIZING 2
#define DC_STATE_INSERTING 3
#define DC_EV_HOTKEY 0
#define DC_EV_AUDIO_STARTED 1
#define DC_EV_AUDIO_FAILED 2
#define DC_EV_DEVICE_CHANGED 3
#define DC_EV_LIMIT_REACHED 4
#define DC_EV_RECOGNIZED 5
#define DC_EV_FAILED 6
#define DC_EV_FOCUS_CHANGED 7
#define DC_EV_INSERTED 8
#define DC_EV_SECURE_FIELD 9
#define DC_CMD_START_AUDIO 0
#define DC_CMD_STOP_AUDIO 1
#define DC_CMD_SHOW_OVERLAY 2
#define DC_CMD_HIDE_OVERLAY 3
#define DC_CMD_INSERT_TEXT 4
#define DC_CMD_COPY_TEXT 5
#define DC_CMD_PLAY_SOUND 6
#define DC_OV_RECORDING 0
#define DC_OV_PROCESSING 1
#define DC_OV_SUCCESS 2
#define DC_OV_FOCUS_CHANGED 3
#define DC_OV_ERROR 4
#define DC_OV_LOADING 5
#define DC_OV_CANCELLED 6
#define DC_OV_SECURE_FIELD 7
#define DC_ERR_GENERIC 0
#define DC_ERR_MIC_DENIED 1
#define DC_ERR_ACCESS_DENIED 2
#define DC_ERR_NO_SPEECH 3
#define DC_SND_START 0
#define DC_SND_STOP 1
#define DC_SND_ERROR 2
DcMachine *dc_machine_new(void);
void dc_machine_free(DcMachine *m);
int32_t dc_machine_state(const DcMachine *m);
void dc_machine_set_model_loading(DcMachine *m, int32_t v);
size_t dc_machine_handle(DcMachine *m, int32_t event, int32_t arg, const char *text, DcCommand *out, size_t max);
const char *dc_machine_text(const DcMachine *m); /* текст последней INSERT_TEXT/COPY_TEXT */
size_t dc_recents_count(const DcMachine *m);
const char *dc_recents_get(DcMachine *m, size_t i);
void dc_recents_clear(DcMachine *m);

/* знаки препинания: пост-обработка итогового текста. bits: 1 точка в конце, 2 точки между предложениями, 4 запятые,
 * 8 ?/!, 16 тире и двоеточия, 32 заглавная в начале; 63 — «как распознано». Указатель действителен до следующего вызова на этом потоке. */
const char *dc_punct_apply(const char *text, uint32_t bits, const char *lang);
/* автоопределение языка файла среди языков со скачанной моделью (tinylid из бандла, без сети).
 * dc_detect_sample_ranges: какие куски файла длительностью duration с взять (пары начало/длина в out, до max пар; возвращает число пар).
 * dc_engine_detect_language: pieces[i] — lens[i] сэмплов (16 кГц mono float). 1 — уверенный ответ в lang_out; 0 — ответа нет
 * (мало речи, скачана одна модель, низкая уверенность; догадка, если есть, тоже в lang_out); -1 — ошибка (err). p_out — вероятность 0..1 (или NULL).
 * Вызывать на фоновом потоке, не одновременно с другими вызовами на том же движке. */
size_t dc_engine_detect_candidates(const DcEngine *e);
size_t dc_detect_sample_ranges(double duration, double *out, size_t max);
int32_t dc_engine_detect_language(DcEngine *e, const float *const *pieces, const size_t *lens, size_t n_pieces, char *lang_out, size_t lang_len, float *p_out, char *err, size_t err_len);
/* расшифровка файла: длинный звук целиком (минуты и часы), потоком; обычную диктовку эти функции не затрагивают.
 * dc_transcribe_stream вызывают на фоновом потоке, не одновременно с другими вызовами на том же движке. */
typedef struct DcTranscript DcTranscript;
/* записать в buf до cap сэмплов (16 кГц, mono, float) и вернуть их число; 0 — конец файла; <0 — ошибка */
typedef int64_t (*DcReadFn)(void *user, float *buf, size_t cap);
/* pos_sec — сколько секунд звука уже разобрано; ненулевой результат — отмена */
typedef int32_t (*DcProgressFn)(void *user, double pos_sec);
/* 0 — готово (*out освободить dc_transcript_free), 1 — отменено, -1 — ошибка (текст в err) */
int32_t dc_transcribe_stream(DcEngine *e, const char *lang, DcReadFn read, DcProgressFn progress, void *user, DcTranscript **out, char *err, size_t err_len);
/* То же с паузой (gate из dc_pause_new или NULL): между шагами поток спит, пока хозяин просит паузу; отмена — dc_pause_cancel. */
typedef struct DcPauseGate DcPauseGate;
int32_t dc_transcribe_stream_gated(DcEngine *e, const char *lang, DcReadFn read, DcProgressFn progress, void *user, const DcPauseGate *gate, DcTranscript **out, char *err, size_t err_len);
void dc_transcript_free(DcTranscript *t);
/* знаки препинания (маска как у dc_punct_apply) применяются к сегментам; можно вызывать повторно */
void dc_transcript_set_punct(DcTranscript *t, uint32_t bits, const char *lang);
size_t dc_transcript_count(const DcTranscript *t);
const char *dc_transcript_segment(DcTranscript *t, size_t i, double *start, double *end);   /* до следующего вызова на объекте */
double dc_transcript_duration(const DcTranscript *t);
const char *dc_transcript_language(const DcTranscript *t);
/* fmt: 0 txt, 1 markdown, 2 srt, 3 vtt, 4 json. timestamps — [mm:ss] у абзацев markdown, ui_ru — подписи заголовка по-русски.
 * Указатель действителен до следующего вызова на этом объекте; NULL — неизвестный формат. */
const char *dc_transcript_format(DcTranscript *t, int32_t fmt, const char *file, const char *date, int32_t timestamps, int32_t ui_ru);
/* Пауза задания на время диктовки. Хозяин (оболочка): dc_pause_set(g, 1) при начале диктовки и dc_pause_set(g, 0), когда диктовка
 * полностью закончилась (любым путём); перед своим распознаванием — dc_pause_wait_parked(g, лимит_мс): 1 — рабочий поток
 * реально стоит (или задание кончилось), 0 — лимит вышел (распознавать всё равно можно: у диктовки свой движок).
 * Отмена задания — dc_pause_cancel (будит спящий поток); по окончании задания на любом пути — dc_pause_finish, затем dc_pause_free.
 * Рабочий поток между своими шагами (чтение файла, загрузка модели) вызывает dc_pause_checkpoint: 0 — выйти, задание отменено. */
DcPauseGate *dc_pause_new(void);
void dc_pause_free(DcPauseGate *g);
void dc_pause_set(const DcPauseGate *g, int32_t want);
int32_t dc_pause_is_requested(const DcPauseGate *g);
int32_t dc_pause_is_parked(const DcPauseGate *g);
uint64_t dc_pause_park_count(const DcPauseGate *g);
void dc_pause_cancel(const DcPauseGate *g);
void dc_pause_finish(const DcPauseGate *g);
int32_t dc_pause_wait_parked(const DcPauseGate *g, uint32_t limit_ms);
int32_t dc_pause_checkpoint(const DcPauseGate *g);
#ifdef __cplusplus
}
#endif
#endif

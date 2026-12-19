#include "clip.h"

#include "util.h"

int clip_copy_and_clear(const PassConfig *cfg, const char *text, const char *pass_name)
{
    /*
     * TODO(piece 9):
     *   1. Save the current clipboard text.
     *   2. Put `text` on the clipboard with OpenClipboard / SetClipboardData.
     *   3. Wait cfg->clip_time seconds.
     *   4. Restore the previous contents if the clipboard still holds `text`.
     */
    (void)cfg;
    (void)text;
    (void)pass_name;
    pass_warn("clip_copy_and_clear is not implemented yet.");
    return 1;
}

#include "gpg.h"

#include "util.h"

int gpg_decrypt_file(const PassConfig *cfg, const char *gpg_path, char **plain, size_t *plain_len)
{
    /*
     * TODO(piece 4): run:
     *   gpg --quiet --yes --decrypt --batch --use-agent <file>
     * Capture stdout. Do not write plaintext to a disk file unless editing.
     */
    (void)cfg;
    (void)gpg_path;
    if (plain != NULL) {
        *plain = NULL;
    }
    if (plain_len != NULL) {
        *plain_len = 0;
    }
    pass_warn("gpg_decrypt_file is not implemented yet.");
    return -1;
}

int gpg_encrypt_to_file(const PassConfig *cfg, const char *pass_name,
                        const void *plain, size_t plain_len, const char *out_path)
{
    /*
     * TODO(piece 5): load recipients for pass_name, then run:
     *   gpg --encrypt --recipient ... --output <file>
     * Feed plaintext on stdin. Never put the password on the command line.
     */
    (void)cfg;
    (void)pass_name;
    (void)plain;
    (void)plain_len;
    (void)out_path;
    pass_warn("gpg_encrypt_to_file is not implemented yet.");
    return -1;
}

int gpg_load_recipients(const PassConfig *cfg, const char *pass_name,
                        char recipients[][256], size_t max_recipients, size_t *count)
{
    /* TODO(piece 6): honor PASSWORD_STORE_KEY, then the nearest .gpg-id file. */
    (void)cfg;
    (void)pass_name;
    (void)recipients;
    (void)max_recipients;
    if (count != NULL) {
        *count = 0;
    }
    return -1;
}

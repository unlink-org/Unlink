// Checks the token-file parser against the format documented in docs/driver-link.md.
#include <cstdio>
#include <cstring>

#include "link/link_client.h"

using namespace ulnk::link;

static int failures = 0;
#define CHECK(cond)                                                              \
    do {                                                                         \
        if (!(cond)) {                                                           \
            std::fprintf(stderr, "FAIL %s:%d: %s\n", __FILE__, __LINE__, #cond); \
            ++failures;                                                          \
        }                                                                        \
    } while (0)

static bool parse(const char* s, LinkTarget& t) { return parse_target(s, std::strlen(s), t); }
[[maybe_unused]] static int hint(const char* s, const char* key) { return parse_hint(s, std::strlen(s), key); }

int main() {
    LinkTarget t;
    CHECK(parse("port=40123\ntoken=000102030405060708090a0b0c0d0e0f\n", t));
    CHECK(t.port == 40123 && t.token[0] == 0 && t.token[1] == 1 && t.token[15] == 0x0f);
    CHECK(parse("token=FFfe0102030405060708090a0b0c0d0e\r\nport=1\r\n", t));
    CHECK(t.port == 1 && t.token[0] == 0xff && t.token[1] == 0xfe);

    LinkTarget bad;
    CHECK(!parse("port=0\ntoken=000102030405060708090a0b0c0d0e0f\n", bad));
    CHECK(!parse("port=65536\ntoken=000102030405060708090a0b0c0d0e0f\n", bad));
    CHECK(!parse("port=12x\ntoken=000102030405060708090a0b0c0d0e0f\n", bad));
    CHECK(!parse("port=5000\ntoken=0001\n", bad));
    CHECK(!parse("port=5000\ntoken=zz0102030405060708090a0b0c0d0e0f\n", bad));
    CHECK(!parse("port=5000\n", bad));
    CHECK(!parse("", bad));

    CHECK(hint("port=1\nfps=120\neye_width=2064\n", "fps") == 120);
    CHECK(hint("port=1\nfps=120\neye_width=2064\n", "eye_width") == 2064);
    CHECK(hint("port=1\nfps=120\n", "bitrate_mbps") == -1);
    CHECK(hint("fps=12x\n", "fps") == -1);
    if (failures == 0) std::puts("target_test: ok");
    return failures == 0 ? 0 : 1;
}

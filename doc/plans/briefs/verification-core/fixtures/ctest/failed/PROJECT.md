# Project the `failed/` scenarios were captured from

CMake 4.2.3 project, configured with `/usr/bin/cmake -S . -B build` and built with `/usr/bin/cmake --build build` (cc 15.2.0, linux/x86_64). `ctest` was run by absolute path `/usr/bin/ctest` because the first `ctest` on the capture host PATH is a broken shim (see `fixtures/README.md`). Test names with spaces or `(`, `)`, `{`, `$` are written unquoted into `CTestTestfile.cmake` by this CMake and split into several arguments; the names kept here (`dot.fails`, `x+y`, `a|b`, `q[2]`) survive intact.

## CMakeLists.txt

```cmake
cmake_minimum_required(VERSION 3.16)
project(fixture_ctest C)
enable_testing()

add_executable(cases cases.c)

add_test(NAME alpha_passes COMMAND cases pass)
add_test(NAME beta_fails COMMAND cases abort)
add_test(NAME gamma_passes COMMAND cases pass)

add_test(NAME exits_one COMMAND cases exit1)
add_test(NAME crashes COMMAND cases segv)
add_test(NAME runs_too_long COMMAND cases sleep)
set_tests_properties(runs_too_long PROPERTIES TIMEOUT 1)
add_test(NAME never_built COMMAND ${CMAKE_BINARY_DIR}/does_not_exist)
add_test(NAME skipped_test COMMAND cases skip)
set_tests_properties(skipped_test PROPERTIES SKIP_RETURN_CODE 77)
add_test(NAME expected_to_fail COMMAND cases exit1)
set_tests_properties(expected_to_fail PROPERTIES WILL_FAIL TRUE)
add_test(NAME switched_off COMMAND cases exit1)
set_tests_properties(switched_off PROPERTIES DISABLED TRUE)

add_test(NAME dot.fails COMMAND cases exit1)
add_test(NAME dotXfails COMMAND cases pass)
add_test(NAME output_looks_like_a_summary COMMAND cases fake)
add_test(NAME x+y COMMAND cases exit1)
add_test(NAME xxy COMMAND cases pass)
add_test(NAME a|b COMMAND cases exit1)
add_test(NAME a COMMAND cases pass)
add_test(NAME q[2] COMMAND cases exit1)
```

## cases.c

```c
#include <assert.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

int add(int a, int b) { return a + b; }

int main(int argc, char **argv) {
  const char *mode = argc > 1 ? argv[1] : "pass";
  if (strcmp(mode, "abort") == 0) {
    assert(add(2, 2) == 5);
  } else if (strcmp(mode, "exit1") == 0) {
    fprintf(stderr, "expected 5, got %d\n", add(2, 2));
    return 1;
  } else if (strcmp(mode, "segv") == 0) {
    raise(SIGSEGV);
  } else if (strcmp(mode, "sleep") == 0) {
    sleep(30);
  } else if (strcmp(mode, "skip") == 0) {
    return 77;
  } else if (strcmp(mode, "fake") == 0) {
    puts("The following tests FAILED:");
    puts("\t  9 - not_a_real_test (Failed)");
    return 0;
  }
  assert(add(2, 2) == 4);
  return 0;
}
```


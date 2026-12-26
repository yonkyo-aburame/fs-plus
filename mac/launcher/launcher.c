// Lanceur de FS Plus : démarre FranceStudent IA avec l'addon.
// Installé dans une copie de l'application officielle sous le nom francestudent-gpt ;
// le vrai binaire est renommé francestudent-gpt.real à côté.

#include <mach-o/dyld.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

int main(int argc, char **argv) {
    (void)argc;
    char path[4096];
    uint32_t size = sizeof(path);
    if (_NSGetExecutablePath(path, &size) != 0) {
        fprintf(stderr, "FS Plus : chemin du lanceur introuvable\n");
        return 1;
    }
    char dir[4096];
    snprintf(dir, sizeof(dir), "%s", path);
    char *slash = strrchr(dir, '/');
    if (slash == NULL) {
        return 1;
    }
    *slash = '\0';

    char real[4200];
    int n = snprintf(real, sizeof(real), "%s/francestudent-gpt.real", dir);
    if (n < 0 || (size_t)n >= sizeof(real) || access(real, X_OK) != 0) {
        fprintf(stderr, "FS Plus : FranceStudent IA introuvable (%s)\n", real);
        return 1;
    }

    // L'addon est dans les données de l'utilisateur, hors de l'application.
    const char *home = getenv("HOME");
    if (home != NULL && getenv("FS_PLUS_OFF") == NULL) {
        char dylib[4200];
        int m = snprintf(
            dylib, sizeof(dylib),
            "%s/Library/Application Support/FS Plus/fsplus.dylib", home
        );
        if (m > 0 && (size_t)m < sizeof(dylib) && access(dylib, R_OK) == 0) {
            setenv("DYLD_INSERT_LIBRARIES", dylib, 1);
        }
    }

    argv[0] = real;
    execv(real, argv);
    perror("FS Plus : lancement");
    return 1;
}

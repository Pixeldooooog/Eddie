"""Atomic replacement on Darwin. The old verified application stays at candidate."""
import ctypes
import os
import stat


def exchange(candidate, installed):
    for path in (candidate, installed):
        if path.name != "Eddie.app" or not stat.S_ISDIR(path.lstat().st_mode):
            raise ValueError("Expected an unlinked application directory")
    if candidate.samefile(installed) or candidate.stat().st_dev != installed.stat().st_dev:
        raise ValueError("Choose distinct applications on the same filesystem")
    if installed.resolve() in candidate.resolve().parents or candidate.resolve() in installed.resolve().parents:
        raise ValueError("Applications cannot be nested")
    lib = ctypes.CDLL(None, use_errno=True)
    rename = lib.renamex_np
    rename.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    if rename(os.fsencode(candidate), os.fsencode(installed), 2):  # RENAME_SWAP
        err = ctypes.get_errno()
        raise OSError(err, os.strerror(err))

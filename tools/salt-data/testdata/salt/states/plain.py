import os


def present(name):
    return {}


try:
    import foo

    def optional(name):
        return {}

except ImportError:
    pass

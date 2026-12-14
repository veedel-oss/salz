def render(jinja_env):
    jinja_env.filters["indent"] = None
    jinja_env.globals["odict"] = dict
    jinja_env.tests["list"] = None

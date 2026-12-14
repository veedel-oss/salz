
/etc/http/conf/http.conf:
  file.managed:
    - source: salt://apache/http.conf
    - template: jinja
    - context:
        custom_var: "override"
    - defaults:
        custom_var: "default value"
        other_var: 123

/etc/http/conf/http.conf:
  file.managed:
    - source: salt://apache/http.conf
    - mode: 644
    - template: jinja
    - context: { custom_var: "override" }
    - defaults: {
      custom_var: "default value",
      other_var: 123
      }


/etc/http/conf/http.conf:
    file.managed:
        - source: salt://apache/http.conf
        - template: jinja
        - context:
              custom_var: "override"
        - defaults:
            custom_var: "default value"
            other_var: 123

/etc/http/conf/http.conf:
  file.managed:
    - source: salt://apache/http.conf
    - template: jinja
    - context:
      custom_var: "override"  # noqa: 219
    - defaults:
        custom_var: "default value"
        other_var: 123

/etc/http/conf/http.conf:
  file.managed:
    - source: salt://apache/http.conf
    - template: jinja
    - context:  # noqa: 219
      custom_var: "override"
    - defaults:
        custom_var: "default value"
        other_var: 123

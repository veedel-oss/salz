{%if x %}
/tmp/a:
  file.managed:
    - source: salt://{{ a}}/x
    - mode: 644
{% endif %}

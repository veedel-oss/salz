{% for name in ['web', 'db'] %}
{{ name }}:
  docker_container.running:
    - image: {{ name }}
{% endfor %}

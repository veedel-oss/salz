{% load_yaml as volumes %}
- data
- logs
{% endload %}
{% for volume in volumes %}
{{ volume }}:
  docker_volume.present: []
{% endfor %}

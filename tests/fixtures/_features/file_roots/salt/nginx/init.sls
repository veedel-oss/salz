{% from "nginx/map.jinja" import container %}
web:
  {{ container }}:
    - image: nginx

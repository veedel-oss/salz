
{%- set example='good' +%}

{% raw %}
    # The following line should be ignored as it is placed in a Jinja escape
    # block
    {%-set example='bad'+%}
{% endraw %}

SELECT
    a.user_id,
    t.group_id AS task_group,
    t.name AS task_name,
    t.color AS task_color,
    t.emoji AS task_emoji,
    a.start_time,
    a.end_time
FROM activities a
JOIN tasks t ON t.id = a.task_id
WHERE t.group_id = ANY($1)
ORDER BY a.start_time DESC
LIMIT $2

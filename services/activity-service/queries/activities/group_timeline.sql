SELECT
    a.user_id,
    t.name AS task_name,
    t.color AS task_color,
    t.emoji AS task_emoji,
    a.start_time,
    a.end_time
FROM activities a
JOIN tasks t ON t.id = a.task_id
WHERE t.group_id = $1
    AND a.start_time <= $2
    AND (a.end_time IS NULL OR a.end_time >= $3)
ORDER BY a.start_time

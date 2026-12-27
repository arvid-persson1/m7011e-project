SELECT
    a.user_id,
    t.id,
    t.name,
    t.color,
    t.emoji,
    t.group_id,
    a.start_time,
    a.end_time
FROM activities a
JOIN tasks t ON t.id = a.task_id
WHERE t.group_id = ANY($1)
ORDER BY a.start_time DESC
LIMIT $2

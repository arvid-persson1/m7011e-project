SELECT
    t.id,
    t.name,
    t.color,
    t.emoji,
    t.group_id,
    a.start_time
FROM activities a
JOIN tasks t ON t.id = a.task_id
WHERE a.user_id = $1
    AND a.end_time IS NULL

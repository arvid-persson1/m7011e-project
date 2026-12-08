SELECT COUNT(*) AS "count!"
FROM activities a
JOIN tasks t ON t.id = a.task_id
WHERE t.group_id = $1
    AND a.end_time IS NULL

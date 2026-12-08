SELECT id, start_time
FROM activities
WHERE user_id = $1
    AND end_time IS NULL
FOR UPDATE

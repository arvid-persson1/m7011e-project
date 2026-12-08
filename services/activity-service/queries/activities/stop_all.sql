UPDATE activities
SET end_time = GREATEST(start_time, $2)
WHERE user_id = $1
    AND end_time IS NULL

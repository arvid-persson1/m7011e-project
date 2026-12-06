UPDATE groups
SET image = $2,
    image_ext = $3
WHERE id = $1

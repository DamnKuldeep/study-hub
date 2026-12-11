-- Audio and video files imported before they had their own kind were filed as "other".
UPDATE items SET kind = 'media'
 WHERE kind = 'other'
   AND blob_hash IN (SELECT hash FROM blobs WHERE lower(ext) IN
        ('mp4','m4v','mov','webm','mkv','ogv','avi','mp3','wav','m4a','ogg','flac','aac','opus'));

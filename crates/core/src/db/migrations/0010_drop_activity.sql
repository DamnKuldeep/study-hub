-- Study-time tracking and the daily goal were removed.
DROP TABLE IF EXISTS activity;
DELETE FROM settings WHERE key = 'daily_goal_minutes';

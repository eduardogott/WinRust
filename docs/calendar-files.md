# Calendar files (.ics) in the calendar

The calendar under the taskbar clock can show the events of iCalendar files: the format in which Google Calendar, Outlook,
Thunderbird, airlines and event pages give away a calendar.

Add a file in the bar's settings, **Date and time**, **Calendar files (.ics)**. Up to 20 files can be added; the same
place takes one off the list again, which does not touch the file.

- A day with an event has a dot. Click it to see its events under the month, together with its reminders. The wheel moves
  through a longer list.
- Repeating events, their exceptions and moved times are followed, and times come from the event's time zone to yours.
- The files are read again when the calendar opens and they have changed. Nothing is written to them and nothing is
  downloaded: to update a calendar, save the exported file over the old one.

What is left out: events that repeat by the hour, by week number or by day of the year show on their first day only; a
change to "this and all following" events moves the one it names; tasks (`VTODO`) and the alarms in a file are not used.

Limits, as a file can come from anybody: 16 MB and 20 000 events for each file, 2 000 entries of one file in a month. A
repeating event that began over a century ago and has a number of times may end early.

The list of files is kept in `%APPDATA%\topbar-ics.txt`, one path per line.

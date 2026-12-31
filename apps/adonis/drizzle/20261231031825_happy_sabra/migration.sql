ALTER TABLE `items` ADD `stat` text;--> statement-breakpoint
ALTER TABLE `items` ADD `statBonus` integer DEFAULT 0 NOT NULL;--> statement-breakpoint
ALTER TABLE `players` ADD `spent` text DEFAULT '{}' NOT NULL;
CREATE TABLE `fight_rewards` (
	`guildId` text NOT NULL,
	`pair` text NOT NULL,
	`at` integer NOT NULL,
	CONSTRAINT `fight_rewards_pk` PRIMARY KEY(`guildId`, `pair`)
);
--> statement-breakpoint
CREATE TABLE `items` (
	`id` integer PRIMARY KEY AUTOINCREMENT,
	`guildId` text NOT NULL,
	`userId` text NOT NULL,
	`slot` text NOT NULL,
	`rarity` text NOT NULL,
	`name` text NOT NULL,
	`description` text NOT NULL,
	`attack` integer NOT NULL,
	`defence` integer NOT NULL,
	`equipped` integer DEFAULT false NOT NULL,
	CONSTRAINT `fk_items_guildId_userId_players_guildId_userId_fk` FOREIGN KEY (`guildId`,`userId`) REFERENCES `players`(`guildId`,`userId`) ON DELETE CASCADE
);
--> statement-breakpoint
CREATE TABLE `players` (
	`guildId` text NOT NULL,
	`userId` text NOT NULL,
	`xp` integer DEFAULT 0 NOT NULL,
	`fullAt` integer DEFAULT 0 NOT NULL,
	CONSTRAINT `players_pk` PRIMARY KEY(`guildId`, `userId`)
);
--> statement-breakpoint
CREATE TABLE `runs` (
	`guildId` text NOT NULL,
	`userId` text NOT NULL,
	`step` integer NOT NULL,
	`depth` integer DEFAULT 0 NOT NULL,
	`xp` integer DEFAULT 0 NOT NULL,
	`loot` text NOT NULL,
	`story` text NOT NULL,
	`encounter` text,
	`updatedAt` integer NOT NULL,
	CONSTRAINT `runs_pk` PRIMARY KEY(`guildId`, `userId`),
	CONSTRAINT `fk_runs_guildId_userId_players_guildId_userId_fk` FOREIGN KEY (`guildId`,`userId`) REFERENCES `players`(`guildId`,`userId`) ON DELETE CASCADE
);
--> statement-breakpoint
CREATE UNIQUE INDEX `one_item_per_slot` ON `items` (`guildId`,`userId`,`slot`) WHERE "items"."equipped" = 1;
ALTER TABLE cameras ADD COLUMN onvif_port INTEGER CHECK (onvif_port BETWEEN 1 AND 65535);
ALTER TABLE camera_identity ADD COLUMN onvif_port INTEGER CHECK (onvif_port BETWEEN 1 AND 65535);
ALTER TABLE camera_identity ADD COLUMN ptz_supported INTEGER CHECK (ptz_supported IN (0, 1));
